use super::{Labels, Sample, Short};

// The letter "ё" is written as "е" in the whole file, as in Microsoft's style
// guide and GitHub's Russian documentation. No word here changes its meaning
// by that.

/// One form for 1, 21, 31, one for 2 to 4, 22 to 24, and one for the rest,
/// which 11 to 14 belong to.
fn plural(n: usize, one: &str, few: &str, many: &str) -> String {
    let form = match (n % 10, n % 100) {
        (_, 11..=14) => many,
        (1, _) => one,
        (2..=4, _) => few,
        _ => many,
    };
    format!("{n} {form}")
}

pub const LABELS: Labels = Labels {
    columns: ["Ждут вас", "На ревью", "Готовы к слиянию", "Слиты сегодня"],
    columns_short: ["Ждут вас", "На ревью", "Готовы", "За сегодня"],
    columns_tab: ["Ждут вас", "Ревью", "Готовы", "Сегодня"],
    merged: "слито",
    month_merged: "Слито за месяц",
    open: "Открыто",
    open_count: |n| format!("открыто: {n}"),
    draft_count: |n| plural(n, "черновик", "черновика", "черновиков"),
    all_repos: "все репозитории",
    excluded_count: |n| format!("исключено репозиториев: {n}"),
    organizations_only: "только ваши организации",
    finding_organizations: "поиск ваших организаций",
    no_organizations: "Вы не состоите ни в одной организации",
    today_merged: |n| format!("слито сегодня: {n}"),
    just_updated: "только что обновлено",
    updated_ago: |age| format!("обновлено {age} назад"),
    loading: "загрузка",
    loading_left: |n| format!("загрузка, осталось: {n}"),
    retry_in: |wait| format!("повтор через {wait}"),
    slowed_down: |every| format!("лимит почти исчерпан, раз в {every}"),
    empty_column: "пусто",
    more_above: |n| format!("↑{n}"),
    more_below: |n| format!("↓{n}"),
    density: ["Отступы: авто", "Отступы: малые", "Отступы: большие"],
    too_small: "Немного увеличьте окно",

    // "сейчас" is the standard word, but it leaves 7 cells in the narrowest
    // lane, and "конфликт" needs 8.
    now: "<1мин",
    seconds: |n| format!("{n}с"),
    // Not "м", which is the metre.
    minutes: |n| format!("{n}мин"),
    hours: |n| format!("{n}ч"),
    days: |n| format!("{n}дн"),
    ago: |age| format!("{age} назад"),

    person: str::to_owned,
    and_others: |first, n| format!("{first} +{n}"),
    former_user: "удаленный пользователь",
    hidden_team: "скрытая команда",

    conflict: "конфликт слияния",
    ci_failed: "сбой CI",
    ci_failed_one: |name| format!("сбой CI: {name}"),
    ci_failed_many: |n| format!("сбой CI: {}", plural(n, "проверка", "проверки", "проверок")),
    changes_requested: "запрошены правки",
    // Names follow a colon everywhere, so that they need no case ending.
    changes_requested_by: |who| format!("запрошены правки: {who}"),
    threads: |n| {
        plural(
            n,
            "комментарий без ответа",
            "комментария без ответа",
            "комментариев без ответа",
        )
    },
    threads_or_more: |n| format!("{n}+ комментариев без ответа"),
    comments: |n| format!("{n} ревью без ответа"),
    behind: "ветка отстает",
    blocked: "не выполнены правила слияния",
    no_reviewer: "ревью не запрошено",
    rereview_not_requested: "повторное ревью не запрошено",
    draft: "черновик",
    rereview_by: |who| format!("запрошено повторное ревью: {who}"),
    details_missing: "подробности недоступны",
    ci_running: "идет CI",
    approved_ci_running: "одобрено, идет CI",
    // Not "проверяется", because "проверка" is a check of CI in this file.
    checking_merge: "уточняется возможность слияния",
    parent_first: |n| format!("ждет слияния #{n}"),
    in_merge_queue: "в очереди слияния",
    approved: "одобрено, CI пройден",
    approved_no_ci: "одобрено, без CI",
    no_review_needed: "ревью не требуется",
    pushed_after_approval: "новые коммиты после одобрения",
    also_threads: "есть комментарии без ответа",
    also_comments: "есть ревью без ответа",
    on_hold: "на паузе",
    on_hold_for: |why| format!("на паузе: {why}"),
    followups: |n| format!("на потом: {n}"),
    followups_in_pr: |n| format!("на потом: {n}, есть PR"),

    // "59мин" and "260дн" take 5 cells, so 8 are left for each of these.
    short: Short {
        ci_failed: "сбой CI",
        ci_running: "идет CI",
        merged: "слито",
        conflict: "конфликт",
        changes_requested: "правки",
        comments: |n| {
            if n % 10 == 1 && n % 100 != 11 {
                format!("ждет {n}")
            } else {
                format!("ждут {n}")
            }
        },
        behind: "отстает",
        blocked: "правила",
        no_reviewer: "позвать",
        rereview_not_requested: "еще раз",
        rereview: "повторно",
        details_missing: "нет инфо",
        checking_merge: "уточняем",
        parent_first: |n| format!("за #{n}"),
        in_merge_queue: "очередь",
        approved: "одобрено",
        no_review_needed: "успех CI",
        no_review_no_ci: "без CI",
        followups: |n| format!("потом: {n}"),
        has_pr: "есть PR",
    },

    sample: Sample {
        search: "Фильтры поиска",
        csv: "Экспорт в CSV",
        guide: "Быстрый старт",
        steps: "Шаги установки",
        retry: "Повтор отправки",
        invite: "Приглашения",
        colors: "Настройки цвета",
        load: "Чтение настроек",
        terms: "Общий глоссарий",
        empty_query: "Похоже, фильтр срабатывает и при пустом тексте",
        reuse: "Здесь подойдет уже существующая функция",
        asked: "С тегами это тоже работает?",
        answered: "Да, проверено на трех тегах",
        name: "`flag` лучше назвать `is_filtered`",
        renamed: "Переименовано",
        summary: "Читается хорошо. Остались две мелочи",
        split: "Запрос вынесен в отдельную функцию, чтобы его мог использовать и список",
        later: "LGTM. Сообщения об ошибках можно вынести в отдельный PR",
    },

    // Abbreviated, because the whole row has 80 cells.
    footer: &[
        ("jk", "выбор"),
        ("hl", "колонка"),
        ("enter", "инфо"),
        ("o", "открыть"),
        ("x", "искл."),
        ("a", "орг."),
        ("?", "справка"),
    ],
    footer_quit: ("q", "выход"),
    help_title: "Справка",
    // A key that is one Latin letter is called "клавиша" inside a sentence,
    // because "a" and "o" look like the Russian words "а" and "о".
    help: &[
        ("h l ← →", "сменить колонку, а в подробностях карточку"),
        ("j k ↑ ↓", "выбрать карточку, прокрутить"),
        ("колесо", "прокрутить колонку"),
        ("щелчок", "открыть PR (по строке с номером и названием)"),
        ("1 2 3 4", "перейти к колонке"),
        ("g G", "перейти к первой или последней карточке"),
        ("enter", "показать подробности"),
        ("o", "открыть в браузере"),
        (
            "n N",
            "следующий или предыдущий комментарий (клавиша o откроет его)",
        ),
        ("p", "поставить на паузу или снять с паузы"),
        (
            "d",
            "отметить оставленное на потом сделанным или несделанным",
        ),
        ("f", "все, что оставлено на потом"),
        ("a", "только репозитории ваших организаций или все"),
        ("x", "исключить этот репозиторий"),
        ("u", "отменить последнее исключение"),
        ("e", "выбрать, какие репозитории исключить"),
        ("c", "сменить отступы: авто, малые, большие"),
        ("b", "конфликты между вашими ветками, только локальный git"),
        ("r", "обновить сейчас"),
        ("q", "выйти"),
    ],

    detail_branch: "Ветка",
    detail_state: "Состояние",
    detail_reviewers: "Ревью",
    detail_checks: "Сбои CI",
    detail_threads: "Комментарии без ответа",
    detail_followups: "На потом",
    review_approved: "одобрено",
    review_changes: "запрошены правки",
    review_pending: "запрошено",
    detail_history: "Ранее",
    detail_next: ("n", "далее"),
    review_dismissed: "ревью отклонено",
    bot: "бот",
    talk_waiting: "ждет ответа",
    talk_answered: "есть ответ",
    talk_resolved: "решено",
    talk_not_counted: "бот, не учитывается",
    talk_comment: "комментарий",
    text_cut: |n| {
        format!(
            "Еще {} только на GitHub",
            plural(n, "символ", "символа", "символов")
        )
    },
    on_github: |n| {
        format!(
            "Еще {} только на GitHub",
            plural(
                n,
                "старый комментарий",
                "старых комментария",
                "старых комментариев"
            )
        )
    },
    detail_footer: &[
        ("jk", "прокрутка"),
        ("hl", "карточки"),
        ("o", "открыть"),
        ("esc", "назад"),
    ],
    detail_done: ("d", "отметить сделанным"),
    detail_undo: ("d", "отметить несделанным"),

    followups_empty: "Ничего не оставлено на потом",
    followups_footer: &[
        ("jk", "выбор"),
        ("d", "сделано или нет"),
        ("o", "открыть"),
        ("enter", "инфо"),
        ("esc", "закрыть"),
    ],
    followup_open: "не сделано",
    followup_mine: "вы",
    followup_in: |pr| format!("в {pr}"),
    followup_maybe: |prs| format!("возможно, в {prs}"),

    repos_title: "Какие репозитории исключить",
    repos_empty: "Репозиториев пока нет",
    repos_footer: &[
        ("jk", "перемещение"),
        ("space", "исключить или вернуть"),
        ("esc", "закрыть"),
    ],

    excluded: |repo| format!("Репозиторий {repo} исключен. Нажмите клавишу u, чтобы отменить"),
    included: |repo| format!("Репозиторий {repo} снова на доске"),
    organizations_on: "Только репозитории ваших организаций. Нажмите клавишу a, чтобы показать все",
    organizations_off: "Все репозитории",
    hold_prompt: "Почему на паузе? (необязательно)",
    hold_footer: &[("enter", "поставить на паузу"), ("esc", "отмена")],
    hold_off: |pr| format!("Пауза снята: {pr}"),
    followup_done: |pr| format!("Оставленное на потом сделано: {pr}"),
    followup_undone: |pr| format!("Снова оставлено на потом: {pr}"),
    no_followups: "В этом PR ничего не оставлено на потом",
    one_followup_done: |pr| format!("Отмечено сделанным: {pr}"),
    one_followup_undone: |pr| format!("Отмечено несделанным: {pr}"),
    done: "сделано",
    cannot_open: |url| format!("Не удалось открыть браузер: {url}"),
    cannot_save: |why| format!("Не удалось сохранить: {why}"),
    refreshing: "Обновление",

    offline: "нет связи с GitHub",
    no_gh: "GitHub CLI (gh) не найден. Установите его: https://cli.github.com",
    not_logged_in: |host| format!("вы не вошли, выполните: gh auth login --hostname {host}"),
    login_expired: "сеанс истек, выполните: gh auth login",
    rate_limited: "ожидание сброса лимита",
    server_error: |code| format!("ошибка GitHub ({code})"),
    unreadable: |place| format!("не удалось разобрать ответ ({place})"),
    // Not "отклонил", which is the word for a dismissed review.
    refused: |why| format!("GitHub не принял запрос: {why}"),
    sso_needed: "Некоторые организации требуют единого входа (SSO), поэтому их PR не показаны",
    some_hidden: "Некоторые PR вам недоступны",
    timed_out: "время ожидания истекло",
    no_terminal: "для доски нужен терминал. Для вывода текстом выполните prlane status",

    config_syntax: |path, why| format!("не удалось прочитать настройки ({path}): {why}"),
    config_range: |name, min, max| format!("{name}: допустимы значения от {min} до {max}"),
    config_repo: |got| format!("репозиторий указывается в виде owner/name, а не {got}"),
    config_host: |got| format!("укажите только имя хоста, а не {got}"),
    config_lang: |got| format!("язык не поддерживается: {got}"),
    config_saved: |path| format!("Сохранено: {path}"),

    cli_about: "Канбан-доска в терминале для ваших PR на GitHub",
    cli_examples: "\
Примеры:
  prlane                      Открыть доску
  prlane watch                Обновлять данные, не открывая доску
  prlane status --json        Вывести сохраненную доску в JSON, не обращаясь к GitHub
  prlane status web-app#142   Показать один PR подробно
  prlane config --exclude owner/name",
    cli_watch: "Обновлять данные, не открывая доску",
    cli_status: "Вывести сохраненную доску, не обращаясь к GitHub",
    cli_status_after: "\
Коды завершения:
  0  выведено, данные актуальны
  2  неверные аргументы или подходит несколько PR
  3  выведено, но данные устарели (например, prlane не запущен)
  4  сохраненных данных пока нет
  5  такого PR нет на доске",
    cli_status_target: "web-app#142, owner/name#142, 142 или URL-адрес PR",
    cli_status_json: "Вывести в формате JSON",
    cli_status_history: "Для одного PR вывести также комментарии с ответом и решенные",
    cli_status_column: "Только эта колонка",
    cli_status_branch: "Найти PR по ветке",
    cli_status_max_age: "Завершиться с кодом 3, если данные старше указанного числа секунд",
    cli_status_refresh: "Сначала получить данные с GitHub",
    cli_followups: "Вывести то, что оставлено для другого PR, не обращаясь к GitHub",
    cli_followups_after: "\
Примеры:
  prlane followups                      Что осталось, начиная с самого старого
  prlane followups --json web-app#142   Для одного PR, с полными комментариями
  prlane followups done 3f0c2a91be      Отметить сделанным
Если в описании PR есть ссылка на комментарий, работа делается в этом PR,
а после его слияния она сделана. Коды завершения те же, что у status.",
    cli_followups_target: "Идентификатор или PR, как для status",
    cli_followups_all: "Вывести и то, что сделано",
    cli_followups_done: "Отметить сделанным",
    cli_followups_reopen: "Отметить несделанным",
    cli_followups_id: "Идентификатор",
    cli_config: "Показать или изменить настройки",
    cli_config_exclude: "Исключить репозиторий: не показывать его на доске",
    cli_config_include: "Вернуть исключенный репозиторий на доску",
    cli_config_organizations: "Показывать только репозитории организаций, в которых вы состоите",
    cli_config_animation: "Анимация перемещения карточек",
    cli_config_mouse: "Щелчки и колесо мыши",
    cli_config_density: "Отступы между карточками",
    cli_config_ascii: "Рисовать только символами ASCII",
    cli_config_lang: "Язык интерфейса",
    cli_skill: "Вывести навык, который объясняет ИИ-агентам, как пользоваться prlane",
    cli_doctor: "Проверить вход и измерить стоимость запросов",
    cli_demo_merged: "Начальное число слияний за месяц. Если не указано, по очереди показываются все цвета",
    cli_demo: "Попробовать доску на демонстрационных данных, не обращаясь к GitHub",
    watch_started: |dir| format!("Данные обновляются в {dir}. Чтобы остановить, нажмите Ctrl+C"),

    status_none: "Сохраненных данных пока нет. Запустите prlane или prlane watch",
    status_stale: |age| format!("Данные получены {age} назад и могут отличаться от GitHub"),
    status_not_running: "Данные не обновляются. Запустите prlane или prlane watch",
    status_not_found: |target| format!("Нет на доске: {target}"),
    status_history: |n| {
        format!(
            "Ранее: {}. Чтобы показать их, добавьте --history",
            plural(n, "комментарий", "комментария", "комментариев")
        )
    },
    status_ambiguous: |target, found| format!("Несколько PR подходят под {target}: {found}"),

    doctor_login: |user, host| format!("Вход выполнен: @{user} ({host})"),
    doctor_header: "Измерения по запросам",
    doctor_list: "список",
    doctor_watch: "слежение",
    doctor_detail: "подробности",
    doctor_row: |name, prs, cost, ms| {
        format!(
            "  {name}  {prs} PR  {}  {ms} мс",
            plural(cost as usize, "балл", "балла", "баллов")
        )
    },
    // "около" takes the genitive, whose form for 2 to 4 is the same as for 5.
    doctor_total: |per_hour, limit, percent| {
        format!(
            "Оценка за час: около {} ({percent}% от {limit})",
            plural(per_hour as usize, "балла", "баллов", "баллов")
        )
    },
    doctor_left: |left, limit, reset| format!("Осталось: {left} из {limit} (сброс в {reset})"),
    doctor_ok: "Текущий интервал обновления укладывается в лимит запросов",
    doctor_tight: "Лимит запросов почти исчерпан, поэтому до сброса обновления будут реже",
    doctor_data: |dir| format!("Данные: {dir}"),

    conflicts_title: "Конфликты между ветками",
    conflicts_checking: "Пробуем слияния...",
    conflicts_checked: |n, base| format!("Веток: {n}, сравнение с {base}"),
    conflicts_fetched: |age| format!("fetch {age}"),
    conflicts_none: "Конфликтов нет",
    conflicts_left_out: "Не сравнивались:",
    left_merged: "уже слиты",
    left_gone: "удалены на GitHub",
    left_old: "без изменений 30 дней",
    left_too_many: "не входят в 50 новейших",
    left_not_fetched: "нет на этой машине, нужен git fetch",
    left_cannot_compare: "git не может сравнить",
    conflicts_no_git: "git не найден",
    conflicts_old_git: |v| format!("Нужен git 2.39 или новее. Сейчас: {v}"),
    conflicts_no_repository: "Эта папка не в репозитории git. Откройте prlane внутри репозитория",
    conflicts_no_base: "Основная ветка не найдена. Укажите ее через prlane conflicts --base",
    conflicts_no_remote: |host| {
        format!("Ни один удаленный репозиторий здесь не находится на {host}")
    },
    conflicts_no_access: |repo| format!("GitHub не показывает этому аккаунту репозиторий {repo}"),
    conflicts_unknown: |name| format!("Здесь нет такой ветки или коммита: {name}"),
    conflicts_failed: |why| format!("Ошибка git: {why}"),
    conflicts_footer: &[
        ("jk", "прокрутка"),
        ("r", "проверить снова"),
        ("esc", "закрыть"),
    ],
    cli_conflicts: "Найти ветки, которые будут конфликтовать, ничего не меняя",
    cli_conflicts_after: "\
Примеры:
  prlane conflicts                 Все локальные ветки между собой
  prlane conflicts HEAD            Только то, что касается текущей ветки
  prlane conflicts --others --json Также с открытыми PR других людей
Пробует слияния через git и не трогает ваши файлы и ветки. Изменения без коммита
не видны. Код выхода 0: конфликтов нет, 6: есть, 5: имя неизвестно,
1: проверить не удалось.",
    cli_conflicts_branch: "Только то, что касается этой ветки. HEAD означает текущую",
    cli_conflicts_base: "Целевая ветка, если это не ветка origin по умолчанию",
    cli_conflicts_others: "Сравнить также с открытыми PR других людей. Запрос к GitHub, 1 балл за каждые 100",
};
