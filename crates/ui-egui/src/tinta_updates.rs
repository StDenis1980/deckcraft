//! Tinta Office: how the update check looks for our releases. craft-update's own check asks
//! getartcraft.com first, a server of another project, and offers a finished version only releases
//! that GitHub doesn't mark as pre-releases, while every Tinta preview is marked so: it never found
//! one. A rebranded build asks GitHub for its own releases only, previews included, and Download
//! opens the download page on tintaoffice.com. Nothing about the person is sent, not even the
//! version. The upstream build keeps craft-update's check.

#[cfg(not(target_arch = "wasm32"))]
use craft::update::{
    CheckError, Release,
    http::Fetched,
    release::parse_github_release_list,
    stack_dialogs::{UpdateCheckDialog, UpdatePromptDialog},
    updater::{CheckContext, Updater},
    version::{offers_update, parse},
};

/// `updater` with this module's check in a rebranded build.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn with_check(updater: Updater) -> Updater {
    if deckcraft_engine::brand::REBRANDED { updater.with_check(std::sync::Arc::new(check)) } else { updater }
}

/// Turns the updater's prompt into a notice with Download and Later. craft-update offers Update and
/// Restart to every standalone Linux copy without looking at the release's files, but our builds aren't
/// signed yet and carry other names than it installs, so a rebranded build never replaces itself.
/// `done` says that the prompt on `host` was turned already. Call it after [`Updater::run`].
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn download_only(host: &mut craft::ui::dialog::DialogHost, updater: &Updater, done: &mut bool) {
    if !deckcraft_engine::brand::REBRANDED || !updater.prompt_open() {
        *done = false;
        return;
    }
    if let Some(prompt) = host.get_mut::<UpdatePromptDialog>()
        && !std::mem::replace(done, true)
    {
        *prompt = UpdatePromptDialog::new(prompt.release().clone(), env!("CARGO_PKG_VERSION"), false);
    }
}

/// The result dialog of a check. A rebranded build never installs a release itself ([`download_only`]).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn check_dialog() -> UpdateCheckDialog {
    let dialog = UpdateCheckDialog::new(env!("CARGO_PKG_VERSION"));
    if deckcraft_engine::brand::REBRANDED { dialog.with_self_updating(false) } else { dialog }
}

/// Where a chosen Download leads: `release` upstream, the site's page in `lang` in a rebranded build.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn download_url(release: String, lang: &str) -> String {
    if deckcraft_engine::brand::REBRANDED { download_page(lang).to_owned() } else { release }
}

#[cfg(not(target_arch = "wasm32"))]
fn check(cx: &CheckContext) -> Result<Option<Release>, CheckError> {
    let repo = cx.app.repo;
    match cx.http()?.get_api(&format!("https://api.github.com/repos/{repo}/releases?per_page=10"), None)? {
        Fetched::Body { text, .. } => Ok(newer(&text, repo, &cx.version)?),
        Fetched::RateLimited { .. } => Err(CheckError::RateLimited),
        Fetched::NotFound => Err(CheckError::Failed(format!("GitHub has no repository {repo}"))),
        Fetched::NotModified => Ok(None),
    }
}

/// The newest release in GitHub's list `json`, previews included, when it is newer than `running`.
#[cfg(not(target_arch = "wasm32"))]
fn newer(json: &str, repo: &str, running: &str) -> Result<Option<Release>, String> {
    let latest = parse_github_release_list(json, repo, true)?;
    Ok(latest.filter(|release| release.version.as_ref().zip(parse(running)).is_some_and(|(latest, running)| offers_update(latest, &running))))
}

/// Each language's download page on tintaoffice.com (the site's `pages.py`); any other language
/// gets the English one.
const PAGES: &[(&str, &str)] = &[
    ("es", "https://tintaoffice.com/descargar/"),
    ("uk", "https://tintaoffice.com/uk/zavantazhyty/"),
    ("ca", "https://tintaoffice.com/ca/descarrega/"),
    ("ca-valencia", "https://tintaoffice.com/va/descarrega/"),
    ("gl", "https://tintaoffice.com/gl/descargar/"),
    ("eu", "https://tintaoffice.com/eu/deskargatu/"),
    ("fr", "https://tintaoffice.com/fr/telecharger/"),
    ("it", "https://tintaoffice.com/it/scarica/"),
    ("de", "https://tintaoffice.com/de/herunterladen/"),
    ("pl", "https://tintaoffice.com/pl/pobierz/"),
    ("ro", "https://tintaoffice.com/ro/descarca/"),
    ("cs", "https://tintaoffice.com/cs/stahnout/"),
    ("lt", "https://tintaoffice.com/lt/atsisiusti/"),
    ("pt", "https://tintaoffice.com/pt/transferir/"),
    ("pt-br", "https://tintaoffice.com/pt-br/baixar/"),
];

/// The entry for the language `lang` (`es`, `ca-valencia`, `pt_BR`…), else for its first part.
fn find<T: Copy>(table: &[(&str, T)], lang: &str) -> Option<T> {
    let full = lang.replace('_', "-").to_ascii_lowercase();
    let short = full.split('-').next().unwrap_or_default();
    let entry = |code: &str| table.iter().find(|(c, _)| *c == code).map(|(_, value)| *value);
    entry(&full).or_else(|| entry(short))
}

/// Where Download leads: the download page in the interface language `lang`.
pub fn download_page(lang: &str) -> &'static str {
    find(PAGES, lang).unwrap_or("https://tintaoffice.com/en/download/")
}

/// The option in the settings.
pub const AT_START: &str = "Check for new versions when the program starts";
/// Under the option: what the check asks for and what it does not send.
pub const NOTE: &str = "The program asks GitHub, where new versions are published, for the list of versions. GitHub sees your internet address, as any website does. Nothing about you or your documents is sent, and nothing installs by itself.";
/// The heading over the option.
pub const SECTION: &str = "Updates";

const STRINGS: [&str; 3] = [AT_START, NOTE, SECTION];

/// `text` (one of the constants above) in the language `lang`, English when it has none. They are
/// translated here, not in the shared catalogues, so syncing with upstream never conflicts.
pub fn tr(lang: &str, text: &'static str) -> &'static str {
    let Some(i) = STRINGS.iter().position(|s| *s == text) else { return text };
    find(TRANSLATIONS, lang).and_then(|t| t.get(i).copied()).unwrap_or(text)
}

const TRANSLATIONS: &[(&str, [&str; 3])] = &[
    (
        "es",
        [
            "Buscar versiones nuevas al iniciar el programa",
            "El programa pide la lista de versiones a GitHub, donde se publican. GitHub ve su dirección de internet, como cualquier sitio web. No se envía nada sobre usted ni sobre sus documentos, y nada se instala solo.",
            "Actualizaciones",
        ],
    ),
    (
        "ca",
        [
            "Cerca versions noves en iniciar el programa",
            "El programa demana la llista de versions a GitHub, on es publiquen. GitHub veu la vostra adreça d'internet, com qualsevol lloc web. No s'envia res sobre vós ni sobre els vostres documents, i res no s'instal·la sol.",
            "Actualitzacions",
        ],
    ),
    (
        "gl",
        [
            "Buscar versións novas ao iniciar o programa",
            "O programa pide a lista de versións a GitHub, onde se publican. GitHub ve o seu enderezo de internet, como calquera sitio web. Non se envía nada sobre vostede nin sobre os seus documentos, e nada se instala só.",
            "Actualizacións",
        ],
    ),
    (
        "eu",
        [
            "Bilatu bertsio berriak programa abiaraztean",
            "Programak GitHub-i eskatzen dio bertsioen zerrenda, han argitaratzen baitira. GitHub-ek zure interneteko helbidea ikusten du, edozein webgunek bezala. Ez da zuri edo zure dokumentuei buruzko ezer bidaltzen, eta ezer ez da bere kabuz instalatzen.",
            "Eguneraketak",
        ],
    ),
    (
        "uk",
        [
            "Перевіряти нові версії під час запуску програми",
            "Програма запитує список версій у GitHub, де їх публікують. GitHub бачить вашу інтернет-адресу, як і будь-який сайт. Нічого про вас чи ваші документи не надсилається, і ніщо не встановлюється само.",
            "Оновлення",
        ],
    ),
    (
        "fr",
        [
            "Rechercher les nouvelles versions au démarrage du programme",
            "Le programme demande la liste des versions à GitHub, où elles sont publiées. GitHub voit votre adresse internet, comme tout site web. Rien sur vous ni sur vos documents n'est envoyé, et rien ne s'installe tout seul.",
            "Mises à jour",
        ],
    ),
    (
        "it",
        [
            "Cerca nuove versioni all'avvio del programma",
            "Il programma chiede l'elenco delle versioni a GitHub, dove vengono pubblicate. GitHub vede il suo indirizzo internet, come qualsiasi sito web. Non viene inviato nulla su di lei o sui suoi documenti, e nulla si installa da solo.",
            "Aggiornamenti",
        ],
    ),
    (
        "de",
        [
            "Beim Start des Programms nach neuen Versionen suchen",
            "Das Programm fragt GitHub, wo neue Versionen veröffentlicht werden, nach der Versionsliste. GitHub sieht Ihre Internetadresse, wie jede Website. Es wird nichts über Sie oder Ihre Dokumente gesendet, und nichts wird von selbst installiert.",
            "Aktualisierungen",
        ],
    ),
    (
        "pl",
        [
            "Sprawdzaj nowe wersje przy uruchamianiu programu",
            "Program pobiera listę wersji z serwisu GitHub, gdzie są publikowane. GitHub widzi Twój adres internetowy, jak każda strona. Nie są wysyłane żadne informacje o Tobie ani o Twoich dokumentach i nic nie instaluje się samo.",
            "Aktualizacje",
        ],
    ),
    (
        "ro",
        [
            "Caută versiuni noi la pornirea programului",
            "Programul cere lista versiunilor de la GitHub, unde sunt publicate. GitHub vede adresa dvs. de internet, ca orice site web. Nu se trimite nimic despre dvs. sau despre documentele dvs. și nimic nu se instalează singur.",
            "Actualizări",
        ],
    ),
    (
        "cs",
        [
            "Hledat nové verze při spuštění programu",
            "Program se ptá na seznam verzí služby GitHub, kde se zveřejňují. GitHub vidí vaši internetovou adresu jako každý web. O vás ani o vašich dokumentech se nic neodesílá a nic se neinstaluje samo.",
            "Aktualizace",
        ],
    ),
    (
        "lt",
        [
            "Paleidžiant programą ieškoti naujų versijų",
            "Programa paprašo versijų sąrašo iš „GitHub“, kur jos skelbiamos. „GitHub“ mato jūsų interneto adresą, kaip ir bet kuri svetainė. Nieko apie jus ar jūsų dokumentus nesiunčiama ir niekas neįdiegiama savaime.",
            "Naujinimai",
        ],
    ),
    (
        "pt",
        [
            "Procurar novas versões ao iniciar o programa",
            "O programa pede a lista de versões ao GitHub, onde são publicadas. O GitHub vê o seu endereço de internet, como qualquer site. Não é enviado nada sobre si nem sobre os seus documentos, e nada se instala sozinho.",
            "Atualizações",
        ],
    ),
    (
        "pt-br",
        [
            "Procurar novas versões ao iniciar o programa",
            "O programa pede a lista de versões ao GitHub, onde elas são publicadas. O GitHub vê o seu endereço de internet, como qualquer site. Nada sobre você ou seus documentos é enviado, e nada se instala sozinho.",
            "Atualizações",
        ],
    ),
];

/// The words of craft-update's dialogs, which the shared catalogues have in few languages.
const DIALOG: [&str; 16] = [
    "Update available",
    "Update",
    "{app} {version} is available with the latest features and bug fixes.",
    "What's New",
    "All releases are listed at",
    "by {developer}",
    "Check for Updates",
    "Checking for updates…",
    "{app} {running} is the newest version.",
    "The update check failed.",
    "Check Again",
    "Cannot auto-update this installation type. Please download manually.",
    "GitHub's request limit was reached. Try again later.",
    "Check Now",
    "Updates have not been checked yet.",
    "Release Notes",
];

/// `embedded` with a row for each of the update dialogs' words that a language lacks, so the dialogs speak the
/// interface language. A row the catalogues have wins.
pub fn with_words(embedded: &'static craft_i18n::Embedded) -> &'static craft_i18n::Embedded {
    let row = |catalog: &str, word: &str| {
        catalog.lines().any(|line| line.strip_prefix('\t').and_then(|l| l.strip_prefix(word)).is_some_and(|l| l.starts_with('\t')))
    };
    let with = |&(code, shared, app): &(&'static str, &'static str, &'static str)| {
        let words = find(DIALOG_WORDS, code)?;
        let mut added = String::new();
        for (source, translation) in DIALOG.iter().zip(words) {
            if !row(shared, source) && !row(app, source) {
                added.push_str(&format!("\t{source}\t{translation}\n"));
            }
        }
        if added.is_empty() {
            return None;
        }
        let app: &'static str = Box::leak(format!("{}\n{added}", app.trim_end_matches('\n')).into_boxed_str());
        Some((code, shared, app))
    };
    Box::leak(embedded.iter().map(|entry| with(entry).unwrap_or(*entry)).collect())
}

const DIALOG_WORDS: &[(&str, [&str; 16])] = &[
    (
        "es",
        [
            "Actualización disponible",
            "Actualización",
            "{app} {version} está disponible con las últimas funciones y correcciones.",
            "Novedades",
            "Todas las versiones están en",
            "de {developer}",
            "Buscar actualizaciones",
            "Buscando actualizaciones…",
            "{app} {running} es la versión más reciente.",
            "No se pudo comprobar si hay actualizaciones.",
            "Comprobar de nuevo",
            "Esta instalación no se actualiza sola. Descargue la versión nueva desde el sitio web.",
            "Se alcanzó el límite de consultas de GitHub. Inténtelo más tarde.",
            "Comprobar ahora",
            "Todavía no se han buscado actualizaciones.",
            "Notas de la versión",
        ],
    ),
    (
        "ca",
        [
            "Actualització disponible",
            "Actualització",
            "{app} {version} està disponible amb les últimes funcions i correccions.",
            "Novetats",
            "Totes les versions són a",
            "de {developer}",
            "Cerca actualitzacions",
            "S'estan cercant actualitzacions…",
            "{app} {running} és la versió més recent.",
            "No s'ha pogut comprovar si hi ha actualitzacions.",
            "Torna a comprovar",
            "Aquesta instal·lació no s'actualitza sola. Baixeu la versió nova del lloc web.",
            "S'ha arribat al límit de consultes de GitHub. Torneu-ho a provar més tard.",
            "Comprova-ho ara",
            "Encara no s'han cercat actualitzacions.",
            "Notes de la versió",
        ],
    ),
    (
        "gl",
        [
            "Actualización dispoñible",
            "Actualización",
            "{app} {version} está dispoñible coas últimas funcións e correccións.",
            "Novidades",
            "Todas as versións están en",
            "de {developer}",
            "Buscar actualizacións",
            "Buscando actualizacións…",
            "{app} {running} é a versión máis recente.",
            "Non se puido comprobar se hai actualizacións.",
            "Comprobar de novo",
            "Esta instalación non se actualiza soa. Descargue a versión nova desde o sitio web.",
            "Alcanzouse o límite de consultas de GitHub. Ténteo máis tarde.",
            "Comprobar agora",
            "Aínda non se buscaron actualizacións.",
            "Notas da versión",
        ],
    ),
    (
        "eu",
        [
            "Eguneraketa eskuragarri",
            "Eguneraketa",
            "{app} {version} eskuragarri dago, azken funtzio eta zuzenketekin.",
            "Berritasunak",
            "Bertsio guztiak hemen daude:",
            "Egilea: {developer}",
            "Bilatu eguneraketak",
            "Eguneraketak bilatzen…",
            "{app} {running} da bertsio berriena.",
            "Ezin izan da eguneraketarik dagoen egiaztatu.",
            "Egiaztatu berriro",
            "Instalazio hau ez da bere kabuz eguneratzen. Deskargatu bertsio berria webgunetik.",
            "GitHub-en eskaera-muga gainditu da. Saiatu geroago.",
            "Egiaztatu orain",
            "Oraindik ez da eguneraketarik bilatu.",
            "Bertsio-oharrak",
        ],
    ),
    (
        "uk",
        [
            "Доступне оновлення",
            "Оновлення",
            "Доступна {app} {version} з новими можливостями та виправленнями.",
            "Що нового",
            "Усі версії перелічено на",
            "від {developer}",
            "Перевірити оновлення",
            "Перевіряю оновлення…",
            "{app} {running} — найновіша версія.",
            "Не вдалося перевірити оновлення.",
            "Перевірити ще раз",
            "Ця копія не оновлюється сама. Завантажте нову версію із сайту.",
            "Вичерпано ліміт запитів до GitHub. Спробуйте пізніше.",
            "Перевірити зараз",
            "Оновлення ще не перевірялися.",
            "Примітки до версії",
        ],
    ),
    (
        "fr",
        [
            "Mise à jour disponible",
            "Mise à jour",
            "{app} {version} est disponible avec les dernières fonctions et corrections.",
            "Nouveautés",
            "Toutes les versions sont sur",
            "par {developer}",
            "Rechercher des mises à jour",
            "Recherche de mises à jour…",
            "{app} {running} est la version la plus récente.",
            "La recherche de mises à jour a échoué.",
            "Vérifier à nouveau",
            "Cette installation ne se met pas à jour seule. Téléchargez la nouvelle version depuis le site web.",
            "La limite de requêtes de GitHub est atteinte. Réessayez plus tard.",
            "Vérifier maintenant",
            "Les mises à jour n'ont pas encore été recherchées.",
            "Notes de version",
        ],
    ),
    (
        "it",
        [
            "Aggiornamento disponibile",
            "Aggiornamento",
            "{app} {version} è disponibile con le ultime funzioni e correzioni.",
            "Novità",
            "Tutte le versioni sono su",
            "di {developer}",
            "Cerca aggiornamenti",
            "Ricerca di aggiornamenti…",
            "{app} {running} è la versione più recente.",
            "La ricerca di aggiornamenti non è riuscita.",
            "Controlla di nuovo",
            "Questa installazione non si aggiorna da sola. Scarichi la nuova versione dal sito web.",
            "È stato raggiunto il limite di richieste di GitHub. Riprovi più tardi.",
            "Controlla ora",
            "Gli aggiornamenti non sono ancora stati cercati.",
            "Note sulla versione",
        ],
    ),
    (
        "de",
        [
            "Aktualisierung verfügbar",
            "Aktualisierung",
            "{app} {version} ist mit den neuesten Funktionen und Fehlerbehebungen verfügbar.",
            "Neuigkeiten",
            "Alle Versionen finden Sie unter",
            "von {developer}",
            "Nach Aktualisierungen suchen",
            "Suche nach Aktualisierungen…",
            "{app} {running} ist die neueste Version.",
            "Die Suche nach Aktualisierungen ist fehlgeschlagen.",
            "Erneut prüfen",
            "Diese Installation aktualisiert sich nicht selbst. Laden Sie die neue Version von der Website herunter.",
            "Das Anfragelimit von GitHub ist erreicht. Versuchen Sie es später erneut.",
            "Jetzt prüfen",
            "Es wurde noch nicht nach Aktualisierungen gesucht.",
            "Versionshinweise",
        ],
    ),
    (
        "pl",
        [
            "Dostępna aktualizacja",
            "Aktualizacja",
            "Dostępna jest wersja {app} {version} z najnowszymi funkcjami i poprawkami.",
            "Co nowego",
            "Wszystkie wersje są na stronie",
            "autor: {developer}",
            "Sprawdź aktualizacje",
            "Sprawdzanie aktualizacji…",
            "{app} {running} to najnowsza wersja.",
            "Nie udało się sprawdzić aktualizacji.",
            "Sprawdź ponownie",
            "Ta instalacja nie aktualizuje się sama. Pobierz nową wersję ze strony internetowej.",
            "Osiągnięto limit zapytań GitHub. Spróbuj ponownie później.",
            "Sprawdź teraz",
            "Nie sprawdzano jeszcze aktualizacji.",
            "Informacje o wersji",
        ],
    ),
    (
        "ro",
        [
            "Actualizare disponibilă",
            "Actualizare",
            "{app} {version} este disponibil, cu cele mai noi funcții și corecții.",
            "Noutăți",
            "Toate versiunile sunt la",
            "de {developer}",
            "Caută actualizări",
            "Se caută actualizări…",
            "{app} {running} este cea mai nouă versiune.",
            "Căutarea actualizărilor a eșuat.",
            "Verifică din nou",
            "Această instalare nu se actualizează singură. Descărcați versiunea nouă de pe site.",
            "S-a atins limita de cereri GitHub. Încercați din nou mai târziu.",
            "Verifică acum",
            "Actualizările nu au fost căutate încă.",
            "Note de lansare",
        ],
    ),
    (
        "cs",
        [
            "Je k dispozici aktualizace",
            "Aktualizace",
            "{app} {version} je k dispozici s nejnovějšími funkcemi a opravami.",
            "Co je nového",
            "Všechny verze najdete na",
            "autor: {developer}",
            "Vyhledat aktualizace",
            "Vyhledávají se aktualizace…",
            "{app} {running} je nejnovější verze.",
            "Vyhledání aktualizací se nezdařilo.",
            "Zkontrolovat znovu",
            "Tato instalace se neaktualizuje sama. Stáhněte si novou verzi z webu.",
            "Byl dosažen limit požadavků GitHubu. Zkuste to později.",
            "Zkontrolovat nyní",
            "Aktualizace se ještě nevyhledávaly.",
            "Poznámky k verzi",
        ],
    ),
    (
        "lt",
        [
            "Yra naujinimas",
            "Naujinimas",
            "Yra {app} {version} su naujausiomis funkcijomis ir pataisymais.",
            "Kas naujo",
            "Visos versijos išvardytos",
            "kūrėjas: {developer}",
            "Ieškoti naujinimų",
            "Ieškoma naujinimų…",
            "{app} {running} yra naujausia versija.",
            "Nepavyko patikrinti naujinimų.",
            "Tikrinti dar kartą",
            "Ši įdiegta programa pati neatsinaujina. Atsisiųskite naują versiją iš svetainės.",
            "Pasiektas „GitHub“ užklausų limitas. Bandykite vėliau.",
            "Tikrinti dabar",
            "Naujinimų dar neieškota.",
            "Versijos pastabos",
        ],
    ),
    (
        "pt",
        [
            "Atualização disponível",
            "Atualização",
            "{app} {version} está disponível com as últimas funcionalidades e correções.",
            "Novidades",
            "Todas as versões estão em",
            "de {developer}",
            "Procurar atualizações",
            "A procurar atualizações…",
            "{app} {running} é a versão mais recente.",
            "Não foi possível procurar atualizações.",
            "Verificar novamente",
            "Esta instalação não se atualiza sozinha. Transfira a nova versão a partir do site.",
            "Foi atingido o limite de pedidos do GitHub. Tente novamente mais tarde.",
            "Verificar agora",
            "Ainda não foram procuradas atualizações.",
            "Notas da versão",
        ],
    ),
    (
        "pt-br",
        [
            "Atualização disponível",
            "Atualização",
            "{app} {version} está disponível com os recursos e correções mais recentes.",
            "Novidades",
            "Todas as versões estão em",
            "por {developer}",
            "Procurar atualizações",
            "Procurando atualizações…",
            "{app} {running} é a versão mais recente.",
            "Não foi possível procurar atualizações.",
            "Verificar novamente",
            "Esta instalação não se atualiza sozinha. Baixe a nova versão do site.",
            "O limite de solicitações do GitHub foi atingido. Tente novamente mais tarde.",
            "Verificar agora",
            "As atualizações ainda não foram procuradas.",
            "Notas da versão",
        ],
    ),
];

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    /// Every Tinta release so far is marked as a pre-release on GitHub.
    #[test]
    fn a_newer_preview_is_offered_and_an_older_or_draft_one_is_not() {
        const LIST: &str = r#"[
            {"tag_name":"v9.0.0","prerelease":true,"draft":true,"assets":[]},
            {"tag_name":"v0.20.0","prerelease":true,"draft":false,"assets":[]},
            {"tag_name":"v0.21.0","prerelease":true,"draft":false,"assets":[]}]"#;
        let offered = |running| super::newer(LIST, "owner/app", running).unwrap().map(|release| release.tag);
        assert_eq!(offered("0.20.0").as_deref(), Some("v0.21.0"));
        assert_eq!(offered("0.21.0"), None);
        assert_eq!(offered("0.22.0"), None);
        assert!(super::newer("<html>", "owner/app", "0.20.0").is_err(), "a broken answer is no \"up to date\"");
    }

    #[test]
    fn download_opens_the_site_in_the_interface_language() {
        let page = super::download_page;
        assert_ne!(page("uk"), page("en"));
        assert_ne!(page("ca-valencia"), page("ca"));
        assert_eq!(page("pt_PT"), page("pt"));
        assert_eq!(page("ja"), page("en"));
    }

    #[test]
    fn the_update_dialogs_words_fill_in_only_what_a_catalogue_lacks() {
        static TABLE: &craft_i18n::Embedded = &[("uk", "\tLater\tПізніше\n", "\tWhat's New\tНовини"), ("ja", "", "")];
        let out = super::with_words(TABLE);
        assert_eq!(out[0].2.matches("What's New").count(), 1);
        assert!(out[0].2.contains("Новини\n") && out[0].2.contains("\tUpdate available\tДоступне оновлення\n"));
        assert_eq!(out[1], TABLE[1]);
    }
}
