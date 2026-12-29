"""Gera o markdown e os .mmd do kit a partir do model.json.

Uso, na raiz do repositório: python3 tools/gen_kit.py docs/kit docs/kit
(lê o model.json da primeira pasta e reescreve o kit na segunda)
Depois: tools/render_svgs.sh, que redesenha os .svg com o mmdc local.
"""
import json, os, sys

SRC = sys.argv[1]
OUT = sys.argv[2]
m = json.load(open(os.path.join(SRC, 'model.json'), encoding='utf-8'))

bcs = m['boundedContexts']
bc_by = {b['id']: b for b in bcs}
sd_by = {s['id']: s for s in m['subdomains']}
aggs = m['aggregates']
agg_by = {a['id']: a for a in aggs}
CLASS = {'core': 'Core', 'supporting': 'Supporting', 'generic': 'Generic'}
CLASS_LONG = {'core': 'Core Domain', 'supporting': 'Supporting Subdomain', 'generic': 'Generic Subdomain'}
REL = {'open-host-service': ('Open Host Service', 'OHS'), 'customer-supplier': ('Customer/Supplier', 'C/S'),
       'conformist': ('Conformist', 'CF'), 'anticorruption-layer': ('Anticorruption Layer', 'ACL'),
       'shared-kernel': ('Shared Kernel', 'SK'), 'partnership': ('Partnership', 'P'),
       'published-language': ('Published Language', 'PL')}

def classification(bc):
    return sd_by[bc['subdomainIds'][0]]['classification']

def slug(bc):
    return bc['id'][len('bc-'):]

def write(rel, text):
    p = os.path.join(OUT, rel)
    os.makedirs(os.path.dirname(p) or '.', exist_ok=True)
    open(p, 'w', encoding='utf-8').write(text)

def join_pt(items):
    items = list(items)
    if len(items) <= 1:
        return ''.join(items)
    return ', '.join(items[:-1]) + ' e ' + items[-1]

def mtype(t):
    return t.replace('<', '~').replace('>', '~')

def events_of(agg):
    return [e for e in m['domainEvents'] if e['aggregateId'] == agg['id']]

def aggs_of(bc):
    return [a for a in aggs if a['boundedContextId'] == bc['id']]

def node(id_):
    return id_.replace('-', '_')

# ---------- contexto ----------
for bc in bcs:
    d = f"contexts/{slug(bc)}/"
    sd = sd_by[bc['subdomainIds'][0]]
    write(d + 'README.md',
          f"# {bc['label']}\n\n{bc['description']}\n\n## Classificação de subdomínio\n\n"
          f"- {sd['label']} — {CLASS_LONG[sd['classification']]}: {sd['description']}\n\n"
          "## Arquivos deste contexto\n\n- [Aggregates](aggregates.md)\n"
          "- [Entidades e Value Objects](entities-value-objects.md)\n- [Domain Events](domain-events.md)\n")
    out = [f"# {bc['label']} — Aggregates"]
    for a in aggs_of(bc):
        s = [f"### {a['label']}", a['description'],
             f"- **Entidade Raiz**: {a['rootEntity']}\n- **Fronteira de consistência**: {a['consistencyBoundary']}"]
        if a['invariants']:
            s.append("**Invariantes**:\n" + '\n'.join('- ' + i for i in a['invariants']))
        else:
            s.append("**Invariantes**: nenhuma própria. Regra com outro Aggregate, se houver, está na descrição acima e vale igual.")
        cmds = [e for e in events_of(a) if e.get('command')]
        if cmds:
            s.append("**Comandos**:\n" + '\n'.join(f"- `{e['command']}` levanta {e['label']}" for e in cmds))
        out.append('\n\n'.join(s))
    write(d + 'aggregates.md', '\n\n'.join(out) + '\n')

    out = [f"# {bc['label']} — Domain Events"]
    for a in aggs_of(bc):
        evs = events_of(a)
        if not evs:
            continue
        s = [f"## {a['label']}"]
        for e in evs:
            parts = [f"#### {e['label']}"]
            if e.get('command'):
                parts.append(f"**Comando**: `{e['command']}`")
            parts.append(e['description'])
            parts.append("**Payload**:\n" + '\n'.join(f"- `{x['name']}: {x['type']}`" for x in e['attributes']))
            if e['consumers']:
                parts.append("**Consumidores**:\n" + '\n'.join('- ' + agg_by[c]['label'] for c in e['consumers']))
            else:
                parts.append("**Consumidores**:\n- Nenhum Aggregate do modelo reage a este evento; o que vem depois, se houver, está na descrição acima.")
            s.append('\n\n'.join(parts))
        out.append('\n\n'.join(s))
    reacts = []
    for a in aggs_of(bc):
        got = [e for e in m['domainEvents'] if a['id'] in e['consumers']]
        if got:
            reacts.append(f"### {a['label']}\n\n" + '\n'.join(
                f"- {e['label']}, levantado por {agg_by[e['aggregateId']]['label']} ({bc_by[agg_by[e['aggregateId']]['boundedContextId']]['label']})"
                for e in got))
    if reacts:
        out.append("## Reage a\n\n" + '\n\n'.join(reacts))
    write(d + 'domain-events.md', '\n\n'.join(out) + '\n')

    out = [f"# {bc['label']} — Entidades e Value Objects"]
    for a in aggs_of(bc):
        ents = [x for x in m['entities'] if x['aggregateId'] == a['id']]
        vos = [x for x in m['valueObjects'] if x['aggregateId'] == a['id']]
        s = [f"## {a['label']}"]
        for x in ents:
            s.append('\n\n'.join([f"#### {x['label']}{' (raiz)' if x['isRoot'] else ''} — Entidade", x['description'],
                                  f"- **Identidade**: {x['identity']}",
                                  "**Atributos**:\n" + '\n'.join(f"- `{y['name']}: {y['type']}`" for y in x['attributes'])]))
        for x in vos:
            s.append('\n\n'.join([f"#### {x['label']} — Value Object", x['description'],
                                  "**Atributos**:\n" + '\n'.join(f"- `{y['name']}: {y['type']}`" for y in x['attributes'])]))
        root = next(x for x in ents if x['isRoot'])
        lines = ["classDiagram", "  direction TB",
                 f"  accTitle: Aggregate {a['label']}, no Bounded Context {bc['label']} ({CLASS[classification(bc)]})",
                 "  accDescr {", f"    {root['label']} é o Aggregate Root."]
        others = [f"{x['label']} (Entidade)" for x in ents if not x['isRoot']] + [f"{x['label']} (Value Object)" for x in vos]
        if others:
            lines.append(f"    {root['label']} contém {join_pt(others)}.")
        lines.append("  }")
        for x in ents:
            lines.append(f"  class {node(x['id'])}[\"{x['label']}\"] {{")
            lines.append("    <<Aggregate Root>>" if x['isRoot'] else "    <<Entity>>")
            lines += [f"    {y['name']}: {mtype(y['type'])}" for y in x['attributes']]
            lines.append("  }")
        for x in vos:
            lines.append(f"  class {node(x['id'])}[\"{x['label']}\"] {{")
            lines.append("    <<Value Object>>")
            lines += [f"    {y['name']}: {mtype(y['type'])}" for y in x['attributes']]
            lines.append("  }")
        for x in [e for e in ents if not e['isRoot']] + vos:
            lines.append(f"  {node(root['id'])} *-- {node(x['id'])}")
        mmd = '\n'.join(lines) + '\n'
        write(f"{d}diagrams/class-{a['id']}.mmd", mmd)
        s.append("```mermaid\n" + mmd + "```")
        out.append('\n\n'.join(s))
    write(d + 'entities-value-objects.md', '\n\n'.join(out) + '\n')

# ---------- context map ----------
rels = m['contextMap']
lines = ["# Context Map", "", "## Relações", ""]
for r in rels:
    lines.append(f"- {bc_by[r['from']]['label']} → {bc_by[r['to']]['label']} — {REL[r['relationship']][0]}: {r['description']}")
mm = ["flowchart TB", "  accTitle: Context Map", "  accDescr {"]
for r in rels:
    mm.append(f"    {bc_by[r['from']]['label']} é upstream de {bc_by[r['to']]['label']} ({REL[r['relationship']][1]}).")
mm.append("    A seta vai do upstream, que dita o contrato, ao downstream, que se adapta.")
used = []
for r in rels:
    if r['relationship'] not in used:
        used.append(r['relationship'])
mm.append("    " + '. '.join(f"{REL[u][1]}: {REL[u][0]}" for u in used) + '.')
for k, sym, txt in [('core', '●', 'caixa cheia'), ('supporting', '○', 'caixa em contorno'), ('generic', '◌', 'caixa tracejada')]:
    names = [b['label'] for b in bcs if classification(b) == k]
    if names:
        mm.append(f"    {sym} {CLASS[k]}, {txt}: {join_pt(names)}.")
mm.append("  }")
SYM = {'core': '●', 'supporting': '○', 'generic': '◌'}
for b in bcs:
    mm.append(f"  {node(b['id'])}[\"{SYM[classification(b)]} {b['label']}\"]:::{classification(b)}")
for r in rels:
    mm.append(f"  {node(r['from'])} -->|{REL[r['relationship']][1]}| {node(r['to'])}")
cm = '\n'.join(mm) + '\n'
write('context-map.mmd', cm)
write('context-map.md', '\n'.join(lines) + "\n\n## Diagrama\n\n```mermaid\n" + cm + "```\n")

# ---------- event flow ----------
evs = m['domainEvents']
mm = ["flowchart TB", "  accTitle: Event Flow", "  accDescr {"]
order = []
for e in evs:
    for a in [e['aggregateId']] + e['consumers']:
        if a not in order:
            order.append(a)
for e in evs:
    a = agg_by[e['aggregateId']]['label']
    mm.append(f"    {a} levanta {e['label']}" + (f" pelo comando {e['command']}." if e.get('command') else '.'))
    if e['consumers']:
        cs = [agg_by[c]['label'] for c in e['consumers']]
        mm.append(f"    {join_pt(cs)} {'reagem' if len(cs) > 1 else 'reage'} a {e['label']}.")
mm += ["    Cápsula: Aggregate. Retângulo: Domain Event.",
       "    A linha do Aggregate ao Domain Event quer dizer que o Aggregate levanta o evento.",
       "    Quando há comando, o nome dele vai nessa linha.",
       "    A linha do Domain Event ao Aggregate quer dizer que o Aggregate reage ao evento.", "  }"]
for a in order:
    mm.append(f"  {node(a)}([\"{agg_by[a]['label']}\"])")
for e in evs:
    mm.append(f"  {node(e['id'])}[\"{e['label']}\"]")
for e in evs:
    if e.get('command'):
        mm.append(f"  {node(e['aggregateId'])} -->|\"{e['command']}\"| {node(e['id'])}")
    else:
        mm.append(f"  {node(e['aggregateId'])} --> {node(e['id'])}")
    for c in e['consumers']:
        mm.append(f"  {node(e['id'])} --> {node(c)}")
ef = '\n'.join(mm) + '\n'
write('event-flow.mmd', ef)
rows = ["| Evento | Levantado por | Comando | Descrição | Consumidores |", "| --- | --- | --- | --- | --- |"]
for e in evs:
    a = agg_by[e['aggregateId']]
    rows.append(f"| {e['label']} | {a['label']} ({bc_by[a['boundedContextId']]['label']}) | "
                f"{'`' + e['command'] + '`' if e.get('command') else '—'} | {e['description']} | "
                f"{', '.join(agg_by[c]['label'] for c in e['consumers']) or '—'} |")
head = open(os.path.join(SRC, 'event-flow.md'), encoding='utf-8').read().split('## Diagrama')[0]
write('event-flow.md', head + "## Diagrama\n\n```mermaid\n" + ef + "```\n\n## Eventos\n\n" + '\n'.join(rows) + '\n')

# ---------- glossário ----------
out = ["# Ubiquitous Language"]
for b in sorted(bcs, key=lambda b: b['label']):
    terms = sorted([g for g in m['glossary'] if g['boundedContextId'] == b['id']], key=lambda g: g['term'])
    if not terms:
        continue
    out.append(f"## {b['label']}\n\n" + '\n\n'.join(f"### {g['term']}\n\n{g['definition']}\n\n`{g['id']}`" for g in terms))
write('ubiquitous-language.md', '\n\n'.join(out) + '\n')

# ---------- arquitetura ----------
arch = open(os.path.join(SRC, 'architecture.md'), encoding='utf-8').read()
pre = arch.split('### Módulos por Bounded Context')[0]
post = arch[arch.index('- MUST: a consistência eventual'):]
must_aggs = arch[arch.index('- MUST: referencie'):arch.index('### Integração entre Contextos')]
s = ["### Módulos por Bounded Context\n\n" + '\n'.join(f"- {b['label']} `[{b['id']}]`" for b in bcs)]
t = ["| Aggregate | Raiz | Repository | Invariantes protegidas |", "| --- | --- | --- | --- |"]
for a in aggs:
    t.append(f"| {a['label']} `[{a['id']}]` | `{a['rootEntity']}` | `{a['rootEntity']}Repository` | "
             f"{'<br>'.join(a['invariants']) or 'nenhuma própria'} |")
s.append("### Aggregates → Repositories (1 por raiz)\n\n" + '\n'.join(t) + '\n\n' + must_aggs.rstrip())
s.append("### Integração entre Contextos\n\n" + '\n'.join(
    f"- {bc_by[r['from']]['label']} → {bc_by[r['to']]['label']} via {REL[r['relationship']][0]} `[{r['id']}]`" for r in rels))
ec = []
for e in evs:
    for c in e['consumers']:
        ec.append(f"- {agg_by[c]['label']} reage a {e['label']}, levantado por {agg_by[e['aggregateId']]['label']}: "
                  f"consistência eventual entre os dois Aggregates (regra 4) `[{e['id']}]`")
s.append("### Consistência eventual (fato do modelo)\n\n" + '\n'.join(ec))
write('architecture.md', pre + '\n\n'.join(s) + '\n\n' + post)

# ---------- README (descrição) ----------
readme = open(os.path.join(SRC, 'README.md'), encoding='utf-8').read()
rest = readme[readme.index('## Sobre este kit'):]
write('README.md', f"# {m['project']['name']}\n\n## Descrição do domínio\n\n{m['project']['narrative']}\n\n" + rest)
