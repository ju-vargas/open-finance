//! O Claude Code do computador, com a conta que já está logada nele (CC1).
//! Roda isolado (CC4): sem ferramentas além da pesquisa na web, numa pasta
//! vazia, sem as configurações do usuário e com o texto só pela entrada
//! padrão. Nenhuma mensagem do programa vai para a tela ou para o log.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

use app::{Assistant, AssistantError, PreparedQuestion};
use serde::Deserialize;

const ANSWER_TIMEOUT: Duration = Duration::from_secs(180);
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);
/// De quanto em quanto tempo o "Parar" é conferido.
const POLL: Duration = Duration::from_millis(100);
/// O máximo que o programa pode escrever.
const MAX_OUTPUT_BYTES: u64 = 32 * 1024 * 1024;

const WEB_SEARCH: &str = "WebSearch";
const NO_API_KEY: &str = "none";

/// As únicas variáveis que o programa recebe: achar o login, a rede e a
/// pasta temporária. Uma chave de API do ambiente não passa.
const PASSED_VARIABLES: [&str; 24] = [
    "HOME",
    "USER",
    "LOGNAME",
    "LANG",
    "PATH",
    "TMPDIR",
    "XDG_CONFIG_HOME",
    "XDG_RUNTIME_DIR",
    "DBUS_SESSION_BUS_ADDRESS",
    "CLAUDE_CONFIG_DIR",
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "NO_PROXY",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "NODE_EXTRA_CA_CERTS",
    // Windows
    "USERPROFILE",
    "USERNAME",
    "APPDATA",
    "LOCALAPPDATA",
    "SystemRoot",
    "TEMP",
    "TMP",
    "PATHEXT",
];

pub struct ClaudeCode {
    program: Option<PathBuf>,
    timeout: Duration,
}

impl Default for ClaudeCode {
    fn default() -> Self {
        Self::new()
    }
}

impl ClaudeCode {
    /// Procura o programa no `PATH` e nas pastas onde ele se instala: aberto
    /// pelo ícone, o app não recebe o `PATH` do terminal.
    pub fn new() -> Self {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
        Self {
            program: find_program(std::env::var_os("PATH"), home),
            timeout: ANSWER_TIMEOUT,
        }
    }

    /// Um programa e um limite de tempo escolhidos, para os testes.
    pub fn at(program: &Path, timeout: Duration) -> Self {
        Self {
            program: Some(program.to_owned()),
            timeout,
        }
    }

    /// O programa numa pasta vazia e só com as variáveis da lista. A pasta
    /// some quando o valor devolvido sai de uso.
    fn command(&self) -> Result<(Command, tempfile::TempDir), AssistantError> {
        let program = self.program.as_ref().ok_or(AssistantError::NotInstalled)?;
        let folder = tempfile::tempdir().map_err(|_| AssistantError::Failed)?;
        let mut command = Command::new(program);
        command
            .current_dir(folder.path())
            .env_clear()
            .envs(
                PASSED_VARIABLES
                    .iter()
                    .filter_map(|name| Some((*name, std::env::var_os(name)?))),
            )
            .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")
            .env("DISABLE_AUTOUPDATER", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        Ok((command, folder))
    }
}

/// O primeiro que existir. Uma entrada relativa do `PATH` é ignorada.
fn find_program(path: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "claude.exe"
    } else {
        "claude"
    };
    let mut folders: Vec<PathBuf> = path
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    if let Some(home) = home.map(PathBuf::from) {
        folders.push(home.join(".local/bin"));
        folders.push(home.join(".claude/local"));
    }
    folders.push("/usr/local/bin".into());
    folders.push("/opt/homebrew/bin".into());
    folders
        .into_iter()
        .filter(|f| f.is_absolute())
        .map(|f| f.join(name))
        .find(|p| p.is_file())
}

/// O programa rodando: ao sair de uso, em qualquer caminho, é encerrado.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(command: &mut Command) -> Result<Running, AssistantError> {
    command.spawn().map(Running).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => AssistantError::NotInstalled,
        _ => AssistantError::Failed,
    })
}

/// As linhas que o programa escreve, lidas em outra thread. O canal fecha
/// quando a saída acaba ou passa do limite.
fn lines(child: &mut Child) -> Result<Receiver<String>, AssistantError> {
    let out = child.stdout.take().ok_or(AssistantError::Failed)?;
    let (send, receive) = channel();
    thread::spawn(move || {
        for line in BufReader::new(out.take(MAX_OUTPUT_BYTES)).lines() {
            let Ok(line) = line else { return };
            if send.send(line).is_err() {
                return;
            }
        }
    });
    Ok(receive)
}

/// Entrega cada linha a `each` até ela devolver um valor, a saída acabar, o
/// usuário parar ou o tempo esgotar.
fn read_until<T>(
    receive: &Receiver<String>,
    timeout: Duration,
    stop: &AtomicBool,
    mut each: impl FnMut(&str) -> Option<Result<T, AssistantError>>,
) -> Result<T, AssistantError> {
    let started = Instant::now();
    loop {
        if stop.load(Ordering::Acquire) {
            return Err(AssistantError::Stopped);
        }
        if started.elapsed() >= timeout {
            return Err(AssistantError::TimedOut);
        }
        match receive.recv_timeout(POLL) {
            Ok(line) => {
                if let Some(done) = each(&line) {
                    return done;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err(AssistantError::Failed),
        }
    }
}

// ---------- o que o programa escreve ----------

/// Uma linha do `stream-json`. Tipos e campos desconhecidos são ignorados.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Line {
    System(SystemLine),
    StreamEvent {
        event: StreamEvent,
    },
    Result {
        is_error: bool,
        result: Option<String>,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct SystemLine {
    subtype: String,
    tools: Option<Vec<String>>,
    mcp_servers: Option<Vec<serde::de::IgnoredAny>>,
    #[serde(rename = "apiKeySource")]
    api_key_source: Option<String>,
}

impl SystemLine {
    /// Só a pesquisa na web, nenhum servidor MCP e nenhuma chave de API.
    fn is_isolated(&self) -> bool {
        self.tools
            .as_ref()
            .is_some_and(|t| t.iter().all(|t| t == WEB_SEARCH))
            && self.mcp_servers.as_ref().is_some_and(Vec::is_empty)
            && self.api_key_source.as_deref() == Some(NO_API_KEY)
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum StreamEvent {
    MessageStart,
    ContentBlockDelta {
        delta: Delta,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Delta {
    TextDelta {
        text: String,
    },
    #[serde(other)]
    Other,
}

/// Junta os trechos da resposta. Antes de pesquisar, o Claude pode escrever
/// uma mensagem intermediária: cada mensagem nova recomeça o texto, e a
/// linha final traz a resposta que vale.
#[derive(Default)]
struct Reply {
    isolated: bool,
    text: String,
}

impl Reply {
    fn read(
        &mut self,
        line: &str,
        on_text: &mut dyn FnMut(&str),
    ) -> Option<Result<String, AssistantError>> {
        // Uma linha que não é JSON não é resposta.
        let line = serde_json::from_str(line).ok()?;
        match line {
            Line::System(s) if s.subtype == "init" => {
                if !s.is_isolated() {
                    return Some(Err(AssistantError::Unsafe));
                }
                self.isolated = true;
            }
            Line::StreamEvent { event } if self.isolated => match event {
                StreamEvent::MessageStart => self.text.clear(),
                StreamEvent::ContentBlockDelta {
                    delta: Delta::TextDelta { text },
                } => {
                    self.text.push_str(&text);
                    on_text(&self.text);
                }
                StreamEvent::ContentBlockDelta { .. } | StreamEvent::Other => {}
            },
            Line::Result { is_error, result } => {
                return Some(match result {
                    Some(text) if is_error => Err(failure(&text)),
                    Some(text) if self.isolated => Ok(text),
                    _ => Err(AssistantError::Failed),
                });
            }
            Line::System(_) | Line::StreamEvent { .. } | Line::Other => {}
        }
        None
    }
}

/// O motivo, pelo texto do erro. O texto em si não sai daqui.
fn failure(text: &str) -> AssistantError {
    let text = text.to_lowercase();
    if ["not logged in", "/login", "authenticat"]
        .iter()
        .any(|t| text.contains(t))
    {
        AssistantError::NotLoggedIn
    } else if ["usage limit", "hit your", "limit reached"]
        .iter()
        .any(|t| text.contains(t))
    {
        AssistantError::LimitReached
    } else {
        AssistantError::Failed
    }
}

impl Assistant for ClaudeCode {
    /// `claude auth status`: só lê o login local.
    fn check(&self) -> Result<(), AssistantError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Status {
            logged_in: bool,
        }
        let (mut command, _folder) = self.command()?;
        let mut child = start(command.args(["auth", "status"]))?;
        drop(child.0.stdin.take());
        let receive = lines(&mut child.0)?;
        let mut text = String::new();
        read_until(
            &receive,
            CHECK_TIMEOUT.min(self.timeout),
            &AtomicBool::new(false),
            |line| {
                text.push_str(line);
                let status = serde_json::from_str::<Status>(&text).ok()?;
                Some(if status.logged_in {
                    Ok(())
                } else {
                    Err(AssistantError::NotLoggedIn)
                })
            },
        )
    }

    fn ask(
        &self,
        question: &PreparedQuestion,
        on_text: &mut dyn FnMut(&str),
        stop: &AtomicBool,
    ) -> Result<String, AssistantError> {
        let (mut command, _folder) = self.command()?;
        command.args([
            "-p",
            "--safe-mode",
            "--strict-mcp-config",
            "--disable-slash-commands",
            "--no-session-persistence",
            "--tools",
            WEB_SEARCH,
            "--allowedTools",
            WEB_SEARCH,
            "--model",
            "sonnet",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
            "--system-prompt",
            question.instructions(),
        ]);
        let mut child = start(&mut command)?;
        let mut input = child.0.stdin.take().ok_or(AssistantError::Failed)?;
        let text = question.text().to_owned();
        // Em outra thread: um programa que não lê não pode travar o app.
        thread::spawn(move || {
            let _ = input.write_all(text.as_bytes());
        });
        let receive = lines(&mut child.0)?;
        let mut reply = Reply::default();
        read_until(&receive, self.timeout, stop, |line| {
            reply.read(line, on_text)
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn the_program_is_found_without_the_terminal_path() {
        let home = tempfile::tempdir().unwrap();
        let bin = home.path().join(".local/bin");
        std::fs::create_dir_all(&bin).unwrap();
        let name = if cfg!(windows) {
            "claude.exe"
        } else {
            "claude"
        };
        std::fs::write(bin.join(name), "").unwrap();
        let found = find_program(None, Some(home.path().into()));
        assert_eq!(found, Some(bin.join(name)));
        // O do PATH vem antes, e uma entrada relativa não conta.
        let other = tempfile::tempdir().unwrap();
        std::fs::write(other.path().join(name), "").unwrap();
        let path = std::env::join_paths([Path::new("."), other.path()]).unwrap();
        assert_eq!(
            find_program(Some(path), Some(home.path().into())),
            Some(other.path().join(name))
        );
    }

    #[test]
    fn known_failures_by_their_text() {
        for (text, expected) in [
            (
                "Not logged in · Please run /login",
                AssistantError::NotLoggedIn,
            ),
            (
                "You've hit your session limit · resets 3pm",
                AssistantError::LimitReached,
            ),
            (
                "Claude AI usage limit reached|1798486200",
                AssistantError::LimitReached,
            ),
            ("API Error: 500", AssistantError::Failed),
        ] {
            assert_eq!(failure(text), expected, "{text}");
        }
    }
}
