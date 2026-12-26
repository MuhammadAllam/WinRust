//! rust-settings: the Default apps page. Windows lets only the user change a default, so this page reads the current
//! handlers (UserChoiceLatest/UserChoice for each extension, and the Image File Execution Options redirects of wintools)
//! and opens Windows Settings on the app's own page, where one click makes it the default.

use super::*;
use winrust_common::assoc::{PV_APP, PV_EXTS, PV_PROG, WT_REPLACES, WT_TYPES};

/// True when `rel` is a file under Program Files, where the installer puts our tools.
fn installed(rel: &str) -> bool {
    std::path::PathBuf::from(std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into())).join(rel).is_file()
}

/// The ProgId the user picked for a type: UserChoiceLatest on newer Windows 11, else UserChoice.
fn choice(ext: &str) -> Option<String> {
    let base = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.{ext}");
    sys::string(HKEY_CURRENT_USER, &format!(r"{base}\UserChoiceLatest"), "ProgId").or_else(|| sys::string(HKEY_CURRENT_USER, &format!(r"{base}\UserChoice"), "ProgId"))
}

/// The Debugger value of a program redirected through Image File Execution Options.
fn debugger(exe: &str) -> Option<String> {
    sys::string(HKEY_LOCAL_MACHINE, &format!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\{exe}"), "Debugger")
}

/// The user's handler for `ext` is `prog`.
fn is_ours(prog: &str, choice: Option<&str>) -> bool {
    choice.is_some_and(|p| p.eq_ignore_ascii_case(prog))
}

/// The Debugger sends `exe` to wintools.
fn redirected(dbg: Option<&str>) -> bool {
    dbg.is_some_and(|d| d.to_ascii_lowercase().contains("wintools.exe"))
}

fn not_installed() -> String {
    t!("Не установлено", "Not installed", ar: "غير مثبت", ja: "未インストール", pt: "Não instalado", zh: "未安装", es: "No instalado", de: "Nicht installiert", fr: "Non installé", tr: "Yüklenmedi", tw: "尚未安裝", ko: "설치되지 않음", uk: "Не встановлено", pl: "Nie zainstalowano").into()
}

fn default_text() -> String {
    t!("По умолчанию", "Default", ar: "افتراضي", ja: "既定", pt: "Padrão", zh: "默认", es: "Predeterminada", de: "Standard", fr: "Par défaut", tr: "Varsayılan", tw: "預設", ko: "기본값", uk: "За замовчуванням", pl: "Domyślne").into()
}

fn other_app() -> String {
    t!("Другая программа", "Other app", ar: "تطبيق آخر", ja: "別のアプリ", pt: "Outro aplicativo", zh: "其他应用", es: "Otra aplicación", de: "Andere App", fr: "Autre application", tr: "Başka uygulama", tw: "其他應用程式", ko: "다른 앱", uk: "Інша програма", pl: "Inna aplikacja").into()
}

/// "Default", "Default for 4 of 6", "Other app" or "Not installed".
fn status_text(installed: bool, ours: usize, total: usize) -> String {
    if !installed {
        not_installed()
    } else if ours == total {
        default_text()
    } else if ours == 0 {
        other_app()
    } else {
        tf!("По умолчанию: {} из {}", "Default for {} of {}", ar: "افتراضي لـ{} من {}", ja: "既定: {} / {}", pt: "Padrão para {} de {}", zh: "已默认 {} / {} 项", es: "Predeterminada para {} de {}", de: "Standard für {} von {}", fr: "Par défaut pour {} sur {}", tr: "{} / {} için varsayılan", tw: "預設：{} / {} 項", ko: "{} / {}개 기본값", uk: "За замовчуванням: {} із {}", pl: "Domyślna dla {} z {}", ours, total)
    }
}

/// The display name of a handler; its registered name stays the same in every language.
fn app_label(app: &str) -> String {
    match app {
        "WinRust Notepad" => t!("Блокнот WinRust", "WinRust Notepad", ar: "مفكرة WinRust", ja: "WinRust メモ帳", pt: "WinRust Bloco de Notas", zh: "WinRust 记事本", es: "WinRust Bloc de notas", de: "WinRust Editor", fr: "WinRust Bloc-notes", tr: "WinRust Not Defteri", tw: "WinRust 記事本", ko: "WinRust 메모장", uk: "Блокнот WinRust", pl: "Notatnik WinRust").into(),
        "WinRust Player" => t!("Плеер WinRust", "WinRust Player", ar: "مشغّل WinRust", ja: "WinRust プレーヤー", pt: "WinRust Reprodutor de Mídia", zh: "WinRust 媒体播放器", es: "WinRust Reproductor multimedia", de: "WinRust Medienwiedergabe", fr: "WinRust Lecteur multimédia", tr: "WinRust Medya Oynatıcı", tw: "WinRust 媒體播放器", ko: "WinRust 미디어 플레이어", uk: "Плеєр WinRust", pl: "Odtwarzacz WinRust").into(),
        "WinRust Photo Viewer" => t!("Просмотр фотографий WinRust", "WinRust Photo Viewer", ar: "عارض صور WinRust", ja: "WinRust フォト ビューアー", pt: "WinRust Visualizador de Fotos", zh: "WinRust 照片查看器", es: "WinRust Visor de fotos", de: "WinRust Fotoanzeige", fr: "WinRust Visionneuse de photos", tr: "WinRust Fotoğraf Görüntüleyici", tw: "WinRust 相片檢視器", ko: "WinRust 사진 뷰어", uk: "Перегляд фотографій WinRust", pl: "Przeglądarka zdjęć WinRust").into(),
        other => other.to_string(),
    }
}

/// Opens Windows Settings on the app's Default apps page. Direct: common::settings::open swaps rust-explorer's desktop
/// for Explorer, and security::open_uri only lets Defender links through.
pub(super) unsafe fn open(hwnd: HWND, app: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let (op, uri) = (wide("open"), wide(&winrust_common::settings::default_apps_uri(app)));
    unsafe { ShellExecuteW(hwnd, op.as_ptr(), uri.as_ptr(), null(), null(), SW_SHOWNORMAL) };
}

fn other_file_manager_on() -> Option<bool> {
    Some(winrust_common::reg::get_dword(winrust_common::FILE_MANAGER_KEY, "UseFileManager") == Some(1))
}

/// Another program instead of rust-explorer for folders and "show in folder"; only where rust-explorer is installed.
fn file_manager_rows() -> Vec<Row> {
    if winrust_common::file_manager().is_none() {
        return vec![];
    }
    let chosen = winrust_common::chosen_file_manager();
    let name = match chosen.as_deref().filter(|exe| winrust_common::usable_file_manager(exe)).and_then(|exe| exe.file_stem()) {
        Some(stem) => stem.to_string_lossy().into_owned(),
        None => t!("Не выбрана", "Not chosen", ar: "لم يتم الاختيار", ja: "未選択", pt: "Não escolhido", zh: "未选择", es: "Sin elegir", de: "Nicht ausgewählt", fr: "Aucun", tr: "Seçilmedi", tw: "未選擇", ko: "선택 안 함", uk: "Не вибрано", cs: "Nevybráno", pl: "Nie wybrano").into(),
    };
    vec![
        Row::Header(t!("Файловый менеджер", "File manager", ar: "مدير الملفات", ja: "ファイル マネージャー", pt: "Gerenciador de arquivos", zh: "文件管理器", es: "Administrador de archivos", de: "Dateimanager", fr: "Gestionnaire de fichiers", tr: "Dosya yöneticisi", tw: "檔案管理員", ko: "파일 관리자", uk: "Файловий менеджер", cs: "Správce souborů", pl: "Menedżer plików").into()),
        Row::Switch(t!("Открывать папки в другом файловом менеджере", "Open folders in another file manager", ar: "فتح المجلدات في مدير ملفات آخر", ja: "別のファイル マネージャーでフォルダーを開く", pt: "Abrir pastas em outro gerenciador de arquivos", zh: "使用其他文件管理器打开文件夹", es: "Abrir carpetas en otro administrador de archivos", de: "Ordner in einem anderen Dateimanager öffnen", fr: "Ouvrir les dossiers dans un autre gestionnaire de fichiers", tr: "Klasörleri başka bir dosya yöneticisinde aç", tw: "使用其他檔案管理員開啟資料夾", ko: "다른 파일 관리자에서 폴더 열기", uk: "Відкривати теки в іншому файловому менеджері", cs: "Otevírat složky v jiném správci souborů", pl: "Otwieraj foldery w innym menedżerze plików").into(), other_file_manager_on, Op::OtherFileManager),
        Row::Item(t!("Программа файлового менеджера…", "File manager program…", ar: "برنامج مدير الملفات…", ja: "ファイル マネージャーのプログラム…", pt: "Programa do gerenciador de arquivos…", zh: "文件管理器程序…", es: "Programa del administrador de archivos…", de: "Dateimanager-Programm …", fr: "Programme du gestionnaire de fichiers…", tr: "Dosya yöneticisi programı…", tw: "檔案管理員程式…", ko: "파일 관리자 프로그램…", uk: "Програма файлового менеджера…", cs: "Program správce souborů…", pl: "Program menedżera plików…").into(), name, Cmd::PickFileManager),
    ]
}

/// Asks for the program; false when nothing usable was chosen.
pub(super) fn pick_file_manager(hwnd: HWND) -> bool {
    let Some(file) = sys::pick_file(hwnd, "*.exe\0*.exe") else { return false };
    if !winrust_common::usable_file_manager(std::path::Path::new(&file)) {
        note(t!("Выберите другую программу", "Choose a different program", ar: "اختر برنامجًا آخر", ja: "別のプログラムを選んでください", pt: "Escolha outro programa", zh: "请选择其他程序", es: "Elige otro programa", de: "Wähle ein anderes Programm", fr: "Choisissez un autre programme", tr: "Başka bir program seçin", tw: "請選擇其他程式", ko: "다른 프로그램을 선택하세요", uk: "Виберіть іншу програму", cs: "Vyberte jiný program", pl: "Wybierz inny program").into());
        return false;
    }
    winrust_common::reg::set_text(winrust_common::FILE_MANAGER_KEY, "FileManager", &file)
}

/// Off removes the switch (the chosen program is remembered); on asks for a program first when there is none.
pub(super) fn switch_file_manager(hwnd: HWND) {
    use winrust_common::reg;
    if other_file_manager_on() == Some(true) {
        reg::delete_value(winrust_common::FILE_MANAGER_KEY, "UseFileManager");
    } else if winrust_common::chosen_file_manager().is_some_and(|exe| winrust_common::usable_file_manager(&exe)) || pick_file_manager(hwnd) {
        reg::set_dword(winrust_common::FILE_MANAGER_KEY, "UseFileManager", 1);
    }
}

/// Every handler goes to the group it needs: needing setup first, then not installed, then already done.
pub(super) fn rows() -> Vec<Row> {
    let wt = installed(r"wintools\wintools.exe"); // WinRust Notepad, WinRust Player and the redirects
    let pv = installed(r"photoview\photoview.exe");
    let (mut todo, mut missing, mut good): (Vec<Row>, Vec<Row>, Vec<Row>) = (vec![], vec![], vec![]);
    let item = |label: String, status: String, app: Option<&'static str>, done: bool| match app {
        Some(a) => Row::Item(label, status, Cmd::DefaultApps(a.to_string(), done)),
        None => Row::State(label, status, if done { Tone::Good } else { Tone::Todo }),
    };
    let mut add = |label: String, status: String, is_installed: bool, done: bool, app: Option<&'static str>| {
        if !is_installed {
            missing.push(Row::State(label, status, Tone::Off));
        } else if done {
            good.push(item(label, status, app, true));
        } else {
            todo.push(item(label, status, app, false));
        }
    };
    let handlers = WT_TYPES.iter().map(|&(prog, app, _, _, exts)| (prog, app, wt, exts)).chain([(PV_PROG, PV_APP, pv, &PV_EXTS[..])]);
    for (prog, app, is_installed, exts) in handlers {
        let ours = exts.iter().filter(|e| is_ours(prog, choice(e).as_deref())).count();
        add(app_label(app), status_text(is_installed, ours, exts.len()), is_installed, ours == exts.len(), Some(app));
    }
    for exe in WT_REPLACES {
        let done = redirected(debugger(exe).as_deref());
        let status = if !wt { not_installed() } else if done { default_text() } else { other_app() };
        add(exe.to_string(), status, wt, done, None);
    }
    let mut rows = vec![
        Row::Header(t!("Нажмите на строку приложения WinRust, чтобы открыть её в параметрах Windows.", "Click a WinRust app row to open it in Windows Settings.", ja: "WinRust アプリの行をクリックすると Windows の設定で開きます。", pt: "Clique em uma linha de aplicativo WinRust para abri-la nas Configurações do Windows.", zh: "点击 WinRust 应用行可在 Windows 设置中打开。", es: "Haz clic en una fila de aplicación WinRust para abrirla en Configuración de Windows.", de: "Klicke auf eine Zeile einer WinRust-App, um sie in den Windows-Einstellungen zu öffnen.", fr: "Cliquez sur une application WinRust pour l’ouvrir dans les paramètres Windows.", tr: "Bir WinRust uygulama satırına tıklayarak Windows Ayarları'nda açın.", tw: "按一下 WinRust 應用程式列即可在 Windows 設定中開啟。", ko: "WinRust 앱 행을 클릭하면 Windows 설정에서 열립니다.", uk: "Натисніть на рядок програми WinRust, щоб відкрити її в параметрах Windows.", ar: "انقر صف تطبيق WinRust لفتحه في إعدادات Windows.", pl: "Kliknij wiersz aplikacji WinRust, aby otworzyć ją w Ustawieniach Windows.").into()),
        Row::Header(t!("В списке приложений выбирайте", "In the app list, choose", ja: "アプリの一覧で選ぶもの", pt: "Na lista de aplicativos, escolha", zh: "在应用列表中选择", es: "En la lista de aplicaciones, elige", de: "In der App-Liste auswählen", fr: "Dans la liste des applications, choisissez", tr: "Uygulama listesinde seçin", tw: "在應用程式清單中選擇", ko: "앱 목록에서 선택", uk: "У списку програм вибирайте", pl: "Na liście aplikacji wybierz").into()),
        Row::Info(app_label("WinRust Notepad"), "wintools.exe".into()),
        Row::Info(app_label("WinRust Player"), "wintools.exe".into()),
        Row::Info(app_label(PV_APP), "photoview.exe".into()),
    ];
    if !todo.is_empty() {
        rows.push(Row::Header(tf!("Требуется настроить: {}", "Needs setup: {}", ar: "يحتاج إلى إعداد: {}", ja: "要設定: {}", pt: "Precisa de configuração: {}", zh: "需要设置：{}", es: "Falta configurar: {}", de: "Einrichtung nötig: {}", fr: "À configurer\u{00a0}: {}", tr: "Ayarlanması gereken: {}", tw: "需要設定：{}", ko: "설정 필요: {}", uk: "Потрібно налаштувати: {}", pl: "Do skonfigurowania: {}", todo.len())));
        rows.extend(todo);
    }
    if !missing.is_empty() {
        rows.push(Row::Header(tf!("Не установлено: {}", "Not installed: {}", ar: "غير مثبت: {}", ja: "未インストール: {}", pt: "Não instalados: {}", zh: "未安装：{}", es: "No instalados: {}", de: "Nicht installiert: {}", fr: "Non installés\u{00a0}: {}", tr: "Yüklenmeyenler: {}", tw: "尚未安裝：{}", ko: "설치되지 않음: {}", uk: "Не встановлено: {}", pl: "Nie zainstalowano: {}", missing.len())));
        rows.extend(missing);
    }
    if !good.is_empty() {
        rows.push(Row::Header(tf!("Уже настроено: {}", "Set up: {}", ar: "الإعداد: {}", ja: "設定済み: {}", pt: "Configurados: {}", zh: "已设置：{}", es: "Configurados: {}", de: "Eingerichtet: {}", fr: "Configurés\u{00a0}: {}", tr: "Ayarlanmış: {}", tw: "已設定：{}", ko: "설정됨: {}", uk: "Уже налаштовано: {}", pl: "Skonfigurowano: {}", good.len())));
        rows.extend(good);
    }
    rows.extend(file_manager_rows());
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice_matches_our_progid_in_any_case() {
        assert!(is_ours("WinRustText", Some("WinRustText")));
        assert!(is_ours("WinRustText", Some("winrusttext")));
        assert!(!is_ours("WinRustText", Some("AppX4ztfk9wxr86nxmzzq47px0nh0e58b8fw")));
        assert!(!is_ours("WinRustText", None));
    }

    #[test]
    fn debugger_counts_as_wintools_only_when_it_names_our_exe() {
        assert!(redirected(Some("\"C:\\Program Files\\wintools\\wintools.exe\"")));
        assert!(redirected(Some("\"C:\\Program Files\\wintools\\WINTOOLS.EXE\"")));
        assert!(!redirected(Some("\"C:\\Program Files\\other\\other.exe\"")));
        assert!(!redirected(None));
    }

    #[test]
    fn status_names_whether_our_app_is_the_default() {
        let partial = status_text(true, 4, 6);
        assert!(partial.contains('4') && partial.contains('6'));
        assert_eq!(status_text(true, 6, 6), default_text());
        assert_eq!(status_text(true, 0, 6), other_app());
        assert_eq!(status_text(false, 6, 6), not_installed()); // a missing tool is never "Default"
        assert_ne!(partial, default_text());
    }
}
