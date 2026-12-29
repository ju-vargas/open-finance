//! O cliente HTTP do Pluggy (PL5): destino fixo, sem redirecionamento nem
//! proxy, com limite de tempo e de tamanho. Nenhum erro carrega a resposta.

use std::time::Duration;

use ingestion::SourceError;
use ureq::Agent;
use ureq::http::Response;
use zeroize::Zeroizing;

const PRODUCTION_BASE: &str = "https://api.pluggy.ai";
const MAX_BODY_BYTES: u64 = 16 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(30);

/// O que a chamada devolveu, antes de virar um erro da porta.
pub(super) enum Reply {
    Ok(Zeroizing<Vec<u8>>),
    NotFound,
    Failed(SourceError),
}

pub(super) struct Http {
    agent: Agent,
    base: String,
}

impl Http {
    pub(super) fn production() -> Self {
        Self::build(PRODUCTION_BASE.to_owned(), true)
    }

    /// Só para os testes, com um endereço local já conferido.
    pub(super) fn loopback(base: String) -> Self {
        Self::build(base, false)
    }

    fn build(base: String, https_only: bool) -> Self {
        let agent = Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .max_redirects(0)
            .http_status_as_error(false)
            .https_only(https_only)
            .proxy(None)
            .build()
            .into();
        Self { agent, base }
    }

    /// POST com corpo JSON (só o `/auth`).
    pub(super) fn post_json(&self, path: &str, body: &[u8]) -> Reply {
        let result = self
            .agent
            .post(&format!("{}{path}", self.base))
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .send(body);
        reply(result)
    }

    /// GET com a chave no cabeçalho. Os parâmetros são codificados pelo `ureq`.
    pub(super) fn get(&self, path: &str, query: &[(&str, &str)], api_key: &str) -> Reply {
        let mut request = self
            .agent
            .get(&format!("{}{path}", self.base))
            .header("Accept", "application/json")
            .header("X-API-KEY", api_key);
        for (name, value) in query {
            request = request.query(*name, *value);
        }
        reply(request.call())
    }
}

fn reply(result: Result<Response<ureq::Body>, ureq::Error>) -> Reply {
    let Ok(mut response) = result else {
        return Reply::Failed(SourceError::Unavailable);
    };
    match response.status().as_u16() {
        200..=299 => match response
            .body_mut()
            .with_config()
            .limit(MAX_BODY_BYTES)
            .read_to_vec()
        {
            Ok(body) => Reply::Ok(Zeroizing::new(body)),
            Err(ureq::Error::BodyExceedsLimit(_)) => Reply::Failed(SourceError::InvalidResponse),
            Err(_) => Reply::Failed(SourceError::Unavailable),
        },
        401 | 403 => Reply::Failed(SourceError::Unauthorized),
        404 => Reply::NotFound,
        429 | 500..=599 => Reply::Failed(SourceError::Unavailable),
        // Redirecionamentos e os outros códigos: não seguimos nem confiamos.
        _ => Reply::Failed(SourceError::InvalidResponse),
    }
}

impl Reply {
    /// O corpo, ou o erro da porta (404 vira resposta inválida).
    pub(super) fn body(self) -> Result<Zeroizing<Vec<u8>>, SourceError> {
        match self {
            Self::Ok(body) => Ok(body),
            Self::NotFound => Err(SourceError::InvalidResponse),
            Self::Failed(e) => Err(e),
        }
    }
}
