use super::{Labels, Sample, Short};

// European Portuguese in the spelling of the 1990 agreement. Readers from
// Brazil get the same file, so a word that would mislead them is avoided:
// "excluir" means to delete there, "Prima" a cousin and "rato" a rat.

// Zero takes the plural in Portugal, the singular in Brazil. This follows
// Portugal.
fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub const LABELS: Labels = Labels {
    columns: [
        "Requer ação",
        "Em revisão",
        "Pronto para merge",
        "Merges de hoje",
    ],
    columns_short: ["Requer ação", "Em revisão", "Pronto", "Merges hoje"],
    columns_tab: ["Ação", "Revisão", "Pronto", "Hoje"],
    merged: "merge feito",
    month_merged: "Merges do mês",
    open: "Abertos",
    open_count: |n| plural(n, "aberto", "abertos"),
    draft_count: |n| plural(n, "rascunho", "rascunhos"),
    all_repos: "todos os repositórios",
    excluded_count: |n| plural(n, "repositório oculto", "repositórios ocultos"),
    organizations_only: "só as suas organizações",
    finding_organizations: "a procurar as suas organizações",
    no_organizations: "A sua conta não pertence a nenhuma organização",
    today_merged: |n| plural(n, "merge hoje", "merges hoje"),
    just_updated: "atualizado agora",
    updated_ago: |age| format!("atualizado há {age}"),
    loading: "a carregar",
    loading_left: |n| {
        format!(
            "a carregar, {} {n}",
            if n == 1 { "resta" } else { "restam" }
        )
    },
    retry_in: |wait| format!("nova tentativa dentro de {wait}"),
    slowed_down: |every| format!("limite de taxa baixo, a cada {every}"),
    empty_column: "nada",
    more_above: |n| format!("↑{n}"),
    more_below: |n| format!("↓{n}"),
    density: [
        "Espaçamento: automático",
        "Espaçamento: compacto",
        "Espaçamento: amplo",
    ],
    too_small: "Aumente um pouco a janela",

    now: "agora",
    seconds: |n| format!("{n}s"),
    // CLDR writes "min", since "m" is the metre. It has no short form for
    // "dias", so the day takes "d", its symbol in the SI.
    minutes: |n| format!("{n}min"),
    hours: |n| format!("{n}h"),
    days: |n| format!("{n}d"),
    ago: |age| format!("há {age}"),

    person: str::to_owned,
    and_others: |first, n| format!("{first} +{n}"),
    former_user: "um utilizador eliminado",
    hidden_team: "uma equipa não visível",

    conflict: "conflito",
    ci_failed: "CI falhou",
    ci_failed_one: |name| format!("CI falhou: {name}"),
    ci_failed_many: |n| format!("CI falhou: {}", plural(n, "verificação", "verificações")),
    changes_requested: "alterações pedidas",
    changes_requested_by: |who| format!("alterações pedidas por {who}"),
    threads: |n| plural(n, "comentário por responder", "comentários por responder"),
    threads_or_more: |n| format!("{n}+ comentários por responder"),
    comments: |n| plural(n, "revisão por responder", "revisões por responder"),
    behind: "branch desatualizado",
    blocked: "bloqueado pelas regras de merge",
    no_reviewer: "revisão não pedida",
    rereview_not_requested: "nova revisão não pedida",
    draft: "rascunho",
    rereview_by: |who| format!("nova revisão pedida a {who}"),
    details_missing: "detalhes não disponíveis",
    ci_running: "CI em execução",
    approved_ci_running: "aprovado, CI em execução",
    checking_merge: "a analisar o merge",
    parent_first: |n| format!("aguarda o merge de #{n}"),
    in_merge_queue: "na fila de merge",
    approved: "aprovado, CI passou",
    approved_no_ci: "aprovado, sem CI",
    no_review_needed: "revisão não necessária",
    pushed_after_approval: "novos commits após a aprovação",
    also_threads: "comentários por responder",
    also_comments: "revisões por responder",
    on_hold: "em pausa",
    on_hold_for: |why| format!("em pausa: {why}"),
    followups: |n| plural(n, "pendência", "pendências"),
    followups_in_pr: |n| format!("{}, em PR", plural(n, "pendência", "pendências")),

    short: Short {
        ci_failed: "falha CI",
        ci_running: "em CI",
        merged: "merge",
        conflict: "conflito",
        changes_requested: "alterar",
        comments: |n| format!("resp. {n}"),
        behind: "atrasado",
        blocked: "bloqueio",
        no_reviewer: "pedir",
        rereview_not_requested: "repedir",
        rereview: "pedida",
        details_missing: "s/ dados",
        checking_merge: "análise",
        // "após #142" is one cell too wide beside "59min".
        parent_first: |n| format!("pós #{n}"),
        in_merge_queue: "na fila",
        approved: "aprovado",
        no_review_needed: "CI OK",
        no_review_no_ci: "sem CI",
        followups: |n| format!("{n} pend."),
        has_pr: "em PR",
    },

    sample: Sample {
        search: "Filtrar pesquisa",
        csv: "Exportar CSV",
        guide: "Novo guia rápido",
        steps: "Passos iniciais",
        retry: "Reenviar avisos",
        invite: "Convites",
        colors: "Ajuste de cores",
        load: "Ler configuração",
        terms: "Glossário comum",
        empty_query: "Isto também parece filtrar quando o texto está vazio",
        reuse: "Uma função existente poderia fazer isto",
        asked: "Isto também funciona com tags?",
        answered: "Sim, testei com três tags",
        name: "`flag` poderia chamar-se `is_filtered`",
        renamed: "Nome alterado",
        summary: "Lê-se bem. Faltam dois pontos pequenos",
        split: "Passei a consulta para uma função própria, para que a lista também possa usá-la",
        later: "LGTM. As mensagens de erro podem ficar para um PR separado",
    },

    footer: &[
        ("jk", "mover"),
        ("hl", "coluna"),
        ("enter", "detalhes"),
        ("o", "abrir"),
        ("x", "ocultar"),
        ("a", "orgs"),
        ("?", "ajuda"),
    ],
    footer_quit: ("q", "sair"),
    help_title: "Ajuda",
    help: &[
        ("h l ← →", "mudar de coluna, ou de cartão nos detalhes"),
        ("j k ↑ ↓", "escolher um cartão, percorrer"),
        ("roda", "percorrer a coluna"),
        ("clique", "abrir o pull request, no número e no título"),
        ("1 2 3 4", "ir para uma coluna"),
        ("g G", "primeiro ou último cartão"),
        ("enter", "mostrar detalhes"),
        ("o", "abrir no navegador"),
        (
            "n N",
            "comentário seguinte ou anterior (abrir com a tecla o)",
        ),
        ("p", "pôr em pausa, ou retomar"),
        ("d", "concluir pendências, ou anular"),
        ("f", "todas as pendências"),
        ("a", "só repositórios das suas organizações, ou todos"),
        ("x", "ocultar este repositório"),
        ("u", "anular a última ocultação"),
        ("e", "escolher repositórios a ocultar"),
        ("c", "mudar o espaçamento: automático, compacto, amplo"),
        (
            "b",
            "conflitos entre os seus branches, vistos pelo git local",
        ),
        ("r", "atualizar agora"),
        ("q", "sair"),
    ],

    detail_branch: "Branch",
    detail_state: "Estado",
    detail_reviewers: "Revisões",
    detail_checks: "Verificações com falha",
    detail_threads: "Comentários por responder",
    detail_followups: "Pendências",
    review_approved: "aprovou",
    review_changes: "pediu alterações",
    review_pending: "revisão pedida",
    detail_history: "Anteriores",
    detail_next: ("n", "seguinte"),
    review_dismissed: "revisão ignorada",
    bot: "bot",
    talk_waiting: "por responder",
    talk_answered: "respondido",
    talk_resolved: "resolvido",
    talk_not_counted: "bot, não contado",
    talk_comment: "comentário",
    text_cut: |n| format!("Mais {} só no GitHub", plural(n, "caráter", "carateres")),
    on_github: |n| {
        format!(
            "Mais {} só no GitHub",
            plural(n, "comentário antigo", "comentários antigos")
        )
    },
    detail_footer: &[
        ("jk", "percorrer"),
        ("hl", "cartões"),
        ("o", "abrir"),
        ("esc", "voltar"),
    ],
    detail_done: ("d", "concluir pendências"),
    detail_undo: ("d", "reabrir pendências"),

    followups_empty: "Sem pendências",
    followups_footer: &[
        ("jk", "mover"),
        ("d", "concluir ou anular"),
        ("o", "abrir"),
        ("enter", "detalhes"),
        ("esc", "fechar"),
    ],
    followup_open: "por fazer",
    followup_mine: "você",
    followup_in: |pr| format!("em {pr}"),
    followup_maybe: |prs| format!("talvez em {prs}"),

    repos_title: "Repositórios a ocultar",
    repos_empty: "Ainda não há repositórios",
    repos_footer: &[
        ("jk", "mover"),
        ("space", "ocultar ou mostrar"),
        ("esc", "fechar"),
    ],

    excluded: |repo| format!("Repositório {repo} oculto. Pressione u para anular"),
    included: |repo| format!("Repositório {repo} visível de novo"),
    organizations_on: "Só repositórios das suas organizações. Pressione a para ver todos",
    organizations_off: "Todos os repositórios",
    hold_prompt: "Motivo da pausa (opcional)",
    hold_footer: &[("enter", "pôr em pausa"), ("esc", "cancelar")],
    hold_off: |pr| format!("{pr} já não está em pausa"),
    followup_done: |pr| format!("Pendências de {pr} marcadas como concluídas"),
    followup_undone: |pr| format!("Pendências de {pr} reabertas"),
    no_followups: "Este pull request não tem pendências",
    one_followup_done: |pr| format!("Uma pendência de {pr} marcada como concluída"),
    one_followup_undone: |pr| format!("Uma pendência de {pr} reaberta"),
    done: "concluído",
    cannot_open: |url| format!("Não é possível abrir o navegador: {url}"),
    cannot_save: |why| format!("Não é possível guardar: {why}"),
    refreshing: "A atualizar",

    offline: "não é possível contactar o GitHub",
    no_gh: "GitHub CLI (gh) não encontrado. Instale-o a partir de https://cli.github.com",
    not_logged_in: |host| format!("sessão não iniciada, execute: gh auth login --hostname {host}"),
    login_expired: "a sessão expirou, execute: gh auth login",
    rate_limited: "a aguardar o limite de taxa do GitHub",
    server_error: |code| format!("erro do GitHub ({code})"),
    unreadable: |place| format!("não é possível interpretar a resposta ({place})"),
    refused: |why| format!("o GitHub rejeitou o pedido: {why}"),
    sso_needed: "Algumas organizações exigem início de sessão único (SSO), por isso faltam os pull requests delas",
    some_hidden: "Alguns pull requests não estão visíveis para a sua conta",
    timed_out: "tempo limite excedido",
    no_terminal: "o quadro precisa de um terminal. Para texto simples, execute prlane status",

    config_syntax: |path, why| format!("não é possível ler a configuração ({path}): {why}"),
    config_range: |name, min, max| format!("{name} deve estar entre {min} e {max}"),
    config_repo: |got| format!("os repositórios devem ter a forma owner/name, não {got}"),
    config_host: |got| format!("indique só o nome do host, não {got}"),
    config_lang: |got| format!("idioma não suportado: {got}"),
    config_saved: |path| format!("Guardado: {path}"),

    cli_about: "Acompanhar os seus pull requests do GitHub num quadro kanban no terminal",
    cli_examples: "\
Exemplos:
  prlane                      Abrir o quadro
  prlane watch                Manter os dados atualizados sem abrir o quadro
  prlane status --json        Mostrar o quadro guardado em JSON, sem contactar o GitHub
  prlane status web-app#142   Mostrar um pull request em detalhe
  prlane config --exclude owner/name",
    cli_watch: "Manter os dados atualizados sem abrir o quadro",
    cli_status: "Mostrar o quadro guardado, sem contactar o GitHub",
    cli_status_after: "\
Códigos de saída:
  0  mostrado, atualizado
  2  argumentos inválidos, ou vários pull requests correspondem
  3  mostrado, mas antigo (por exemplo, nenhum prlane em execução)
  4  ainda não há dados guardados
  5  esse pull request não está no quadro",
    cli_status_target: "web-app#142, owner/name#142, 142 ou o URL de um pull request",
    cli_status_json: "Mostrar em JSON",
    cli_status_history: "Com um só pull request, incluir também o que foi respondido ou resolvido",
    cli_status_column: "Só esta coluna",
    cli_status_branch: "Encontrar o pull request pelo branch",
    cli_status_max_age: "Sair com 3 se os dados tiverem mais do que este número de segundos",
    cli_status_refresh: "Obter primeiro os dados do GitHub",
    cli_followups: "Listar o que ficou para outro pull request, sem contactar o GitHub",
    cli_followups_after: "\
Exemplos:
  prlane followups                      O que falta, do mais antigo ao mais recente
  prlane followups --json web-app#142   As de um pull request, com os comentários completos
  prlane followups done 3f0c2a91be      Marcar uma como concluída
Um pull request cuja descrição tem o link do comentário trata dessa pendência,
que fica concluída com o merge. Os códigos de saída são os de status.",
    cli_followups_target: "Um ID, ou um pull request como em status",
    cli_followups_all: "Incluir as concluídas",
    cli_followups_done: "Marcar como concluída",
    cli_followups_reopen: "Reabrir",
    cli_followups_id: "O ID de uma pendência",
    cli_config: "Mostrar ou alterar a configuração",
    cli_config_exclude: "Retirar um repositório do quadro",
    cli_config_include: "Voltar a mostrar um repositório oculto",
    cli_config_organizations: "Mostrar só repositórios das organizações a que pertence",
    cli_config_animation: "Animar o movimento dos cartões",
    cli_config_mouse: "Cliques e roda de deslocamento",
    cli_config_density: "Espaçamento entre os cartões",
    cli_config_ascii: "Desenhar só com ASCII",
    cli_config_lang: "Idioma de apresentação",
    cli_skill: "Mostrar a skill que ensina agentes de programação a usar o prlane",
    cli_doctor: "Verificar a sessão e medir o custo das consultas",
    cli_demo_merged: "Número inicial de merges do mês. Se omitido, mostra todas as cores à vez",
    cli_demo: "Experimentar o quadro com dados de exemplo, sem contactar o GitHub",
    watch_started: |dir| format!("A atualizar {dir}. Pressione Ctrl+C para parar"),

    status_none: "Ainda não há dados guardados. Execute prlane ou prlane watch",
    status_stale: |age| format!("Dados de há {age}, podem diferir do GitHub"),
    status_not_running: "Nada está a atualizar os dados. Execute prlane ou prlane watch",
    status_not_found: |target| format!("Não está no quadro: {target}"),
    status_history: |n| {
        format!(
            "Antes disso: {}. Veja com --history",
            plural(n, "comentário", "comentários")
        )
    },
    status_ambiguous: |target, found| {
        format!("Vários pull requests correspondem a {target}: {found}")
    },

    doctor_login: |user, host| format!("Sessão iniciada como @{user} ({host})"),
    doctor_header: "Medido por consulta",
    doctor_list: "lista",
    doctor_watch: "vigia",
    doctor_detail: "detalhe",
    doctor_row: |name, prs, cost, ms| {
        format!(
            "  {name}  {}  {}  {ms} ms",
            plural(prs, "PR", "PRs"),
            plural(cost as usize, "ponto", "pontos")
        )
    },
    doctor_total: |per_hour, limit, percent| {
        format!("Estimativa por hora: cerca de {per_hour} pontos ({percent}% de {limit})")
    },
    doctor_left: |left, limit, reset| format!("Restam: {left} de {limit} (reposição: {reset})"),
    doctor_ok: "O intervalo de atualização atual cabe no limite de taxa",
    doctor_tight: "Resta pouco do limite de taxa, por isso as atualizações abrandam até à reposição",
    doctor_data: |dir| format!("Dados: {dir}"),

    conflicts_title: "Conflitos entre branches",
    conflicts_checking: "A testar os merges...",
    conflicts_checked: |n, base| format!("{} com {base}", plural(n, "branch", "branches")),
    conflicts_fetched: |age| format!("fetch {age}"),
    conflicts_none: "Sem conflitos",
    conflicts_left_out: "Não comparados:",
    left_merged: "já com merge",
    left_gone: "eliminados no GitHub",
    left_old: "sem alterações há 30 dias",
    left_too_many: "fora dos 50 mais recentes",
    left_not_fetched: "não estão nesta máquina, execute git fetch",
    left_cannot_compare: "o git não consegue comparar",
    conflicts_no_git: "git não encontrado",
    conflicts_old_git: |v| format!("É necessário git 2.39 ou mais recente. Este é {v}"),
    conflicts_no_repository: "Esta pasta não está num repositório git. Abra o prlane dentro de um",
    conflicts_no_base: "Branch principal não encontrado. Indique-o com prlane conflicts --base",
    conflicts_no_remote: |host| format!("Nenhum remoto deste repositório está em {host}"),
    conflicts_no_access: |repo| format!("O GitHub não mostra o repositório {repo} a esta conta"),
    conflicts_unknown: |name| format!("Branch ou commit desconhecido aqui: {name}"),
    conflicts_failed: |why| format!("O git falhou: {why}"),
    conflicts_footer: &[
        ("jk", "deslocar"),
        ("r", "verificar de novo"),
        ("esc", "fechar"),
    ],
    cli_conflicts: "Encontrar branches que vão ter conflitos, sem alterar nada",
    cli_conflicts_after: "\
Exemplos:
  prlane conflicts                 Todos os seus branches locais entre si
  prlane conflicts HEAD            Só o que envolve o branch atual
  prlane conflicts --others --json Também os PRs abertos de outras pessoas
Testa os merges com o git e não altera os seus ficheiros nem os branches. O que
ainda não tem commit não é visto. Código de saída 0: sem conflitos, 6: há
conflitos, 5: nome desconhecido, 1: não foi possível verificar.",
    cli_conflicts_branch: "Só o que envolve este branch. HEAD é o atual",
    cli_conflicts_base: "O branch de destino, se não for o predefinido de origin",
    cli_conflicts_others: "Comparar também com PRs abertos de outras pessoas. Pergunta ao GitHub, 1 ponto por cada 100",
};
