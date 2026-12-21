//! English and German text for both programs. Fixed labels are paired below;
//! messages with numbers or paths use formatting methods in the same file.

use std::path::Path;
use std::sync::LazyLock;

/// The UI language is independent of the reviewer's keyboard preference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    /// Default for unavailable or unsupported locales.
    English,
    /// All German regional variants use the same translations.
    German,
}

/// Read the system locale once per process, including for background workers.
pub fn current() -> Language {
    static LANGUAGE: LazyLock<Language> =
        LazyLock::new(|| Language::from_locale(sys_locale::get_locale().as_deref()));
    *LANGUAGE
}

/// Each entry defines a method like `current().open_folder()`. The compiler
/// requires both translations, and no files need to be loaded at runtime.
macro_rules! labels {
    ($($name:ident: $english:literal, $german:literal;)*) => {
        $(
            #[doc = $english]
            pub fn $name(self) -> &'static str {
                match self {
                    Self::English => $english,
                    Self::German => $german,
                }
            }
        )*
    };
}

impl Language {
    /// Compare the primary language tag, accepting both BCP 47 and POSIX forms.
    fn from_locale(locale: Option<&str>) -> Self {
        let tag = locale
            .unwrap_or_default()
            .split(['-', '_', '.', '@'])
            .next();
        if tag.is_some_and(|s| s.eq_ignore_ascii_case("de")) {
            Self::German
        } else {
            Self::English
        }
    }

    labels! {
        // Shared controls and file errors: English, German.
        open_folder: "Open folder…", "Ordner öffnen…";
        loading: "Loading files…", "Bilder werden geladen…";
        scan_failed: "Folder scan interrupted.", "Einlesen des Ordners abgebrochen.";
        date: "Date taken", "Aufnahmedatum";
        cancel: "Cancel", "Abbrechen";
        ok: "OK", "OK";
        invalid_args: "Pass a single folder path or leave it out to choose a folder.", "Gib einen einzelnen Ordnerpfad an oder wähle den Ordner im Programm aus.";
        window_error: "The application window could not open or continue running.", "Das Programmfenster konnte nicht geöffnet oder weiter ausgeführt werden.";
        no_photos: "No supported photos in this folder.", "Dieser Ordner enthält keine unterstützten Fotos.";
        folder_error: "Cannot open folder", "Ordner kann nicht geöffnet werden";
        invalid_document: "Unsupported format, version or score.", "Ungültiges Format, unbekannte Version oder ungültige Bewertung.";
        missing_width: "Missing image width", "Bildbreite fehlt";
        missing_height: "Missing image height", "Bildhöhe fehlt";
        color_space: "Unsupported HEIF color space", "Nicht unterstützter HEIF-Farbraum";
        dimensions: "Invalid HEIF dimensions", "Ungültige HEIF-Bildgröße";

        // Reviewer dialog and viewer.
        choose_photos: "Choose a folder to view photos.", "Wähle einen Ordner mit Fotos aus.";
        reviewer: "Who’s reviewing?", "Wer bewertet die Fotos?";
        resume: "Use the same name to resume your ratings.", "Verwende zum Fortsetzen denselben Namen.";
        preference: "Rating preference", "Bewertungsschema";
        grades: "1 is best (school grades)", "1 ist am besten (Schulnoten)";
        stars: "5 is best (star ratings)", "5 ist am besten (Sterne)";
        start: "Start review", "Bewertung starten";
        reserved_prefix: "Your name cannot start with a dot.", "Dein Name darf nicht mit einem Punkt beginnen.";
        invalid_name: "Choose a short name without path separators, reserved names or filename punctuation.", "Wähle einen kurzen Namen ohne Sonderzeichen. Reservierte Dateinamen sind nicht zulässig.";
        loader_stopped: "Image loader stopped. Try another photo.", "Laden abgebrochen. Versuche es mit einem anderen Foto.";
        display_error: "Could not display this photo", "Foto kann nicht angezeigt werden";
        decode_error: "Could not decode this photo.", "Foto kann nicht dekodiert werden.";
        not_rated: "NOT RATED", "NICHT BEWERTET";
        unsupported_name: "Unsupported filename", "Ungültiger Dateiname";
        one_best: "1 = Best", "1 = Beste Note";
        five_best: "5 = Best", "5 = Bestwert";

        // Saving and recovery.
        saved: "Saved", "Gespeichert";
        saving: "Saving…", "Speichern…";
        unsaved: "Unsaved changes", "Ungespeicherte Änderungen";
        save_failed: "Save failed", "Speichern fehlgeschlagen";
        pending: "Your pending ratings are still in memory.", "Deine ungespeicherten Bewertungen sind noch im Arbeitsspeicher.";
        retry: "Retry save", "Erneut speichern";
        discard: "Discard unsaved ratings and quit", "Ungespeicherte Bewertungen verwerfen und beenden";
        conflict: "Ratings changed on disk. Restore the original file before retrying or reopen to use the disk version.", "Die Bewertungsdatei wurde extern geändert. Stelle vor dem erneuten Speichern die ursprüngliche Datei wieder her oder öffne den Ordner neu, um die geänderte Datei zu laden.";

        // Collect: table, previews and warnings.
        choose_results: "Open a folder to view results.", "Öffne einen Ordner, um die Ergebnisse zu sehen.";
        preview_error: "Preview unavailable", "Vorschau nicht verfügbar";
        filename: "Filename", "Dateiname";
        ratings: "Ratings", "Bewertungen";
        sum: "Sum", "Summe";
        average: "Average", "Durchschnitt";
        warnings: "Ratings warnings…", "Warnungen…";
        skipped: "Skipped ratings", "Übersprungene Bewertungen";
        ratings_folder_error: "Cannot read folder 'picfavr'", "Ordner „picfavr“ kann nicht gelesen werden";

        // Collect: copying and overwrite confirmation.
        copy_selected: "Copy selected… (C)", "Auswahl kopieren… (C)";
        destination: "Copy selected photos to…", "Ausgewählte Fotos kopieren nach…";
        replace: "Replace existing photos?", "Vorhandene Fotos ersetzen?";
        copy_error: "Cannot copy photos", "Fotos können nicht kopiert werden";
        worker_stopped: "Copy worker stopped unexpectedly.", "Kopiervorgang unerwartet abgebrochen.";
        same_folder: "Choose a destination other than the photo folder.", "Wähle einen anderen Zielordner als den Quellordner.";
        invalid_source: "Source is no longer a regular file.", "Die Quelle ist keine reguläre Datei mehr.";
        unapproved: "Destination exists and was not approved for replacement.", "Das Ziel existiert bereits. Das Ersetzen wurde nicht bestätigt.";
        same_file: "Source and destination are identical.", "Quelle und Ziel sind identisch.";
    }

    /// Include the path and the original system diagnostic.
    pub fn read_error(self, path: &Path, error: &std::io::Error) -> String {
        match self {
            Self::English => format!("Cannot read {}: {error}", path.display()),
            Self::German => format!("{} kann nicht gelesen werden: {error}", path.display()),
        }
    }

    /// Keep the reviewer's filename intact when reporting a validation failure.
    pub fn invalid_file(self, name: &str, error: &str) -> String {
        match self {
            Self::English => format!("Invalid {name}.json: {error}"),
            Self::German => format!("{name}.json ist ungültig: {error}"),
        }
    }

    /// Numeric tooltip for the drawn stars.
    pub fn score(self, stars: u8) -> String {
        match self {
            Self::English => format!("{stars} out of 5"),
            Self::German => format!("{stars} von 5"),
        }
    }

    /// Count only photos in the current folder.
    pub fn rated(self, count: usize, total: usize) -> String {
        match self {
            Self::English => format!("Rated: {count}/{total}"),
            Self::German => format!("Bewertet: {count}/{total}"),
        }
    }

    /// Use a 24-hour clock and an unambiguous date in either language.
    pub fn timestamp(self, date: Option<chrono::NaiveDateTime>) -> String {
        let pattern = match self {
            Self::German => "%d.%m.%Y %H:%M:%S",
            Self::English => "%Y-%m-%d %H:%M:%S",
        };
        date.map_or_else(|| "—".into(), |d| d.format(pattern).to_string())
    }

    /// Format only the display value; sorting and JSON stay language-independent.
    pub fn decimal(self, value: f64) -> String {
        let number = format!("{value:.2}");
        match self {
            Self::English => number,
            Self::German => number.replace('.', ","),
        }
    }

    /// Use count labels that work for both one and many.
    pub fn summary(self, total: usize, people: usize, rated: usize) -> String {
        match self {
            Self::English => {
                format!("Photos: {total}   ·   Reviewers: {people}   ·   Rated: {rated}")
            }
            Self::German => {
                format!("Fotos: {total}   ·   Personen: {people}   ·   Bewertet: {rated}")
            }
        }
    }

    /// Current selection size in the Collect footer.
    pub fn selected(self, count: usize, total: usize) -> String {
        match self {
            Self::English => format!("{count} of {total} selected"),
            Self::German => format!("{count} von {total} ausgewählt"),
        }
    }

    /// Show the destination and the exact overwrite count before copying.
    pub fn confirm(self, target: &Path, total: usize, conflicts: usize) -> String {
        let path = target.display();
        match self {
            Self::English => format!(
                "Destination: {path}\nPhotos to copy: {total}\nExisting files to replace: {conflicts}"
            ),
            Self::German => format!(
                "Ziel: {path}\nZu kopierende Fotos: {total}\nZu ersetzende Dateien: {conflicts}"
            ),
        }
    }

    /// Progress counts completed attempts, including failed copies.
    pub fn copying(self, done: usize, total: usize) -> String {
        match self {
            Self::English => format!("Copying… {done} / {total}"),
            Self::German => format!("Kopieren… {done} / {total}"),
        }
    }

    /// The final count includes only successfully copied photos.
    pub fn copied(self, count: usize, total: usize) -> String {
        match self {
            Self::English => format!("Photos copied: {count} of {total}"),
            Self::German => format!("Fotos kopiert: {count} von {total}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Language;

    /// Select German by language, regardless of region or locale syntax.
    #[test]
    fn language_selection() {
        for locale in ["de", "de-DE", "de-AT", "de-CH", "DE_de.UTF-8"] {
            assert_eq!(Language::from_locale(Some(locale)), Language::German);
        }
        for locale in [None, Some(""), Some("en-DE"), Some("fr"), Some("den")] {
            assert_eq!(Language::from_locale(locale), Language::English);
        }
    }

    /// Exercise a fixed label, a formatted message and decimal rounding.
    #[test]
    fn localized_values() {
        assert_eq!(Language::German.open_folder(), "Ordner öffnen…");
        assert_eq!(Language::English.open_folder(), "Open folder…");
        assert_eq!(Language::German.rated(2, 5), "Bewertet: 2/5");
        assert_eq!(Language::English.decimal(14.0 / 3.0), "4.67");
        assert_eq!(Language::German.decimal(14.0 / 3.0), "4,67");
        let date = Some("2024-01-02T03:04:05".parse().unwrap());
        assert_eq!(Language::German.timestamp(date), "02.01.2024 03:04:05");
        assert_eq!(Language::English.timestamp(date), "2024-01-02 03:04:05");
    }
}
