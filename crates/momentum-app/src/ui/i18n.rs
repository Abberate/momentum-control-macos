//! Translations: English, French, Spanish, German, Italian.

use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En = 0,
    Fr = 1,
    Es = 2,
    De = 3,
    It = 4,
}

impl Lang {
    pub const ALL: [Lang; 5] = [Lang::En, Lang::Fr, Lang::Es, Lang::De, Lang::It];

    pub fn code(self) -> &'static str {
        ["en", "fr", "es", "de", "it"][self as usize]
    }

    pub fn native_name(self) -> &'static str {
        ["English", "Français", "Español", "Deutsch", "Italiano"][self as usize]
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        let c = code.to_lowercase();
        Lang::ALL.into_iter().find(|l| c.starts_with(l.code()))
    }

    /// First supported language in the macOS preferences.
    pub fn system() -> Lang {
        #[cfg(target_os = "macos")]
        {
            let langs = objc2_foundation::NSLocale::preferredLanguages();
            for l in langs.iter() {
                if let Some(lang) = Lang::from_code(&l.to_string()) {
                    return lang;
                }
            }
        }
        std::env::var("LANG")
            .ok()
            .and_then(|l| Lang::from_code(&l))
            .unwrap_or(Lang::En)
    }
}

thread_local! {
    static LANG: Cell<Lang> = const { Cell::new(Lang::En) };
}

pub fn set_lang(lang: Lang) {
    LANG.with(|l| l.set(lang));
}

pub fn lang() -> Lang {
    LANG.with(|l| l.get())
}

pub fn t(key: T) -> &'static str {
    key.get(lang())
}

macro_rules! strings {
    ($($key:ident => [$en:expr, $fr:expr, $es:expr, $de:expr, $it:expr $(,)?]),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum T { $($key),* }
        impl T {
            pub fn get(self, lang: Lang) -> &'static str {
                match self { $(T::$key => [$en, $fr, $es, $de, $it][lang as usize]),* }
            }
        }
    };
}

strings! {
    // ---- navigation ----------------------------------------------------------------
    TabControls => ["Controls", "Contrôle", "Control", "Steuerung", "Controlli"],
    TabSound => ["Sound", "Son", "Sonido", "Klang", "Suono"],
    TabSettings => ["Settings", "Réglages", "Ajustes", "Einstellungen", "Impostazioni"],
    Unofficial => ["Unofficial", "Non officielle", "No oficial", "Inoffiziell", "Non ufficiale"],

    // ---- connection ----------------------------------------------------------------
    Connected => ["Connected", "Connecté", "Conectado", "Verbunden", "Connesso"],
    NotConnected => ["Not connected", "Non connecté", "No conectado", "Nicht verbunden", "Non connesso"],
    PhaseWaiting => [
        "Waiting for your headphones…",
        "En attente de votre casque…",
        "Esperando tus auriculares…",
        "Warte auf deine Kopfhörer…",
        "In attesa delle cuffie…",
    ],
    PhaseConnecting => ["Connecting…", "Connexion…", "Conectando…", "Verbinden…", "Connessione…"],
    PhaseLoading => ["Reading your settings…", "Lecture de vos réglages…", "Leyendo tus ajustes…", "Einstellungen werden gelesen…", "Lettura delle impostazioni…"],
    PhaseBusy => ["Controls in use elsewhere", "Commandes utilisées ailleurs", "Controles en uso en otro lugar", "Steuerung anderswo in Gebrauch", "Controlli in uso altrove"],
    PhaseFailed => ["Couldn't read your headphones", "Impossible de lire votre casque", "No se pudieron leer tus auriculares", "Kopfhörer konnten nicht gelesen werden", "Impossibile leggere le cuffie"],
    HintWaiting => [
        "Turn your headphones on and connect them to this Mac as an audio device (System Settings > Bluetooth). The app connects as soon as they are there.",
        "Allumez votre casque et connectez-le à ce Mac comme appareil audio (Réglages Système > Bluetooth). L'app se connecte dès qu'il est là.",
        "Enciende tus auriculares y conéctalos a este Mac como dispositivo de audio (Ajustes del Sistema > Bluetooth). La app se conecta en cuanto estén.",
        "Schalte deine Kopfhörer ein und verbinde sie als Audiogerät mit diesem Mac (Systemeinstellungen > Bluetooth). Die App verbindet sich, sobald sie da sind.",
        "Accendi le cuffie e collegale a questo Mac come dispositivo audio (Impostazioni di Sistema > Bluetooth). L'app si collega appena sono disponibili.",
    ],
    HintBusy => [
        "The headphones accept two control apps at a time. Close Smart Control on your phone (or turn its Bluetooth off), then try again.",
        "Le casque accepte deux apps de contrôle à la fois. Fermez Smart Control sur votre téléphone (ou coupez son Bluetooth), puis réessayez.",
        "Los auriculares aceptan dos apps de control a la vez. Cierra Smart Control en tu teléfono (o apaga su Bluetooth) y vuelve a intentarlo.",
        "Die Kopfhörer akzeptieren zwei Steuer-Apps gleichzeitig. Schließe Smart Control auf deinem Handy (oder schalte dort Bluetooth aus) und versuche es erneut.",
        "Le cuffie accettano due app di controllo alla volta. Chiudi Smart Control sul telefono (o spegnine il Bluetooth) e riprova.",
    ],
    Retry => ["Try again", "Réessayer", "Reintentar", "Erneut versuchen", "Riprova"],
    Tagline => [
        "The companion app for your MOMENTUM 4 headphones, on Mac",
        "L'app compagnon de votre casque MOMENTUM 4, sur Mac",
        "La app complementaria de tus auriculares MOMENTUM 4, en Mac",
        "Die Begleit-App für deine MOMENTUM 4 Kopfhörer, auf dem Mac",
        "L'app compagna delle tue cuffie MOMENTUM 4, su Mac",
    ],
    MyDevices => ["My headphones", "Mes casques", "Mis auriculares", "Meine Kopfhörer", "Le mie cuffie"],
    Connect => ["Connect", "Connecter", "Conectar", "Verbinden", "Connetti"],
    ShowAllPaired => ["Show all paired devices", "Afficher tous les appareils jumelés", "Mostrar todos los dispositivos emparejados", "Alle gekoppelten Geräte zeigen", "Mostra tutti i dispositivi abbinati"],
    ShowSennheiserOnly => ["Show Sennheiser headphones only", "Afficher seulement les casques Sennheiser", "Mostrar solo auriculares Sennheiser", "Nur Sennheiser Kopfhörer zeigen", "Mostra solo cuffie Sennheiser"],
    NoDevices => [
        "No MOMENTUM headphones paired with this Mac yet. Hold the power slider for 4 seconds to enter pairing mode, then pair them in System Settings > Bluetooth.",
        "Aucun casque MOMENTUM n'est encore jumelé avec ce Mac. Maintenez le bouton d'alimentation 4 secondes pour passer en mode appairage, puis jumelez-le dans Réglages Système > Bluetooth.",
        "Aún no hay auriculares MOMENTUM emparejados con este Mac. Mantén el interruptor de encendido 4 segundos para entrar en modo de emparejamiento y emparéjalos en Ajustes del Sistema > Bluetooth.",
        "Noch keine MOMENTUM Kopfhörer mit diesem Mac gekoppelt. Halte den Ein-/Aus-Schalter 4 Sekunden, um den Kopplungsmodus zu starten, und kopple sie unter Systemeinstellungen > Bluetooth.",
        "Nessuna cuffia MOMENTUM abbinata a questo Mac. Tieni premuto l'interruttore di accensione per 4 secondi per la modalità di abbinamento, poi abbinale in Impostazioni di Sistema > Bluetooth.",
    ],
    PairNew => ["Pair new headphones", "Jumeler un nouveau casque", "Emparejar unos nuevos", "Neue Kopfhörer koppeln", "Abbina nuove cuffie"],
    InUse => ["In use", "Utilisé", "En uso", "In Verwendung", "In uso"],
    Switch => ["Switch", "Changer", "Cambiar", "Wechseln", "Cambia"],
    Disconnect => ["Disconnect", "Déconnecter", "Desconectar", "Trennen", "Disconnetti"],

    // ---- headphones ----------------------------------------------------------------
    Battery => ["Battery", "Batterie", "Batería", "Akku", "Batteria"],
    Charging => ["Charging", "En charge", "Cargando", "Lädt", "In carica"],
    Charged => ["Charged", "Chargé", "Cargado", "Geladen", "Carica"],
    Firmware => ["Firmware", "Firmware", "Firmware", "Firmware", "Firmware"],
    Hours => ["Up to {h} h left", "Jusqu'à {h} h restantes", "Hasta {h} h restantes", "Bis zu {h} Std. übrig", "Fino a {h} h rimanenti"],

    // ---- noise control -------------------------------------------------------------
    NoiseControl => ["Noise control", "Contrôle du bruit", "Control de ruido", "Geräuschkontrolle", "Controllo del rumore"],
    ModeAdaptive => ["Adaptive", "Adaptatif", "Adaptativo", "Adaptiv", "Adattivo"],
    ModeCustom => ["Custom", "Sur mesure", "Personalizado", "Individuell", "Personalizzato"],
    ModeOff => ["Off", "Désactivé", "Desactivado", "Aus", "Disattivato"],
    DescAdaptive => [
        "The headphones adjust noise cancellation to what is around you, all by themselves.",
        "Le casque dose lui-même la réduction de bruit selon ce qui vous entoure.",
        "Los auriculares ajustan solos la cancelación de ruido según tu entorno.",
        "Die Kopfhörer passen die Geräuschunterdrückung selbst an deine Umgebung an.",
        "Le cuffie regolano da sole la cancellazione del rumore in base all'ambiente.",
    ],
    DescCustom => [
        "You choose the balance: full noise cancellation on the left, the world around you on the right.",
        "Vous choisissez le dosage : réduction de bruit maximale à gauche, le monde qui vous entoure à droite.",
        "Tú eliges el equilibrio: cancelación máxima a la izquierda, el mundo a tu alrededor a la derecha.",
        "Du wählst die Balance: volle Geräuschunterdrückung links, deine Umgebung rechts.",
        "Scegli tu l'equilibrio: cancellazione massima a sinistra, il mondo intorno a destra.",
    ],
    DescOff => [
        "No processing: the most natural sound, and the longest battery life.",
        "Aucun traitement : le son le plus naturel, et la plus longue autonomie.",
        "Sin procesamiento: el sonido más natural y la mayor autonomía.",
        "Keine Verarbeitung: der natürlichste Klang und die längste Akkulaufzeit.",
        "Nessuna elaborazione: il suono più naturale e la massima autonomia.",
    ],
    SliderAnc => ["Noise cancelling", "Réduction de bruit", "Cancelación de ruido", "Geräuschunterdrückung", "Cancellazione"],
    SliderTransparency => ["Transparency", "Transparence", "Transparencia", "Transparenz", "Trasparenza"],
    AntiWind => ["Wind reduction", "Anti-vent", "Reducción de viento", "Windgeräuschreduzierung", "Riduzione del vento"],
    WindOff => ["Off", "Désactivé", "No", "Aus", "No"],
    WindMax => ["Maximum", "Maximal", "Máximo", "Maximal", "Massimo"],
    WindAuto => ["Auto", "Auto", "Auto", "Auto", "Auto"],
    OffShort => ["Off", "Non", "No", "Aus", "No"],
    PanelAnc => ["Cancelling", "Réduction", "Cancelación", "ANC", "Cancellazione"],
    PanelTransparency => ["Transparency", "Transparence", "Transparencia", "Transparenz", "Trasparenza"],

    // ---- sound ---------------------------------------------------------------------
    SoundMode => ["Sound mode", "Mode audio", "Modo de sonido", "Klangmodus", "Modalità audio"],
    AudioNeutral => ["Neutral", "Neutre", "Neutro", "Neutral", "Neutro"],
    AudioEqualizer => ["Equalizer", "Égaliseur", "Ecualizador", "Equalizer", "Equalizzatore"],
    AudioPodcast => ["Podcast", "Podcast", "Pódcast", "Podcast", "Podcast"],
    DescNeutral => [
        "Sennheiser's tuning, untouched. The equalizer is set aside.",
        "Le réglage d'origine de Sennheiser, intact. L'égaliseur est mis de côté.",
        "El ajuste original de Sennheiser, intacto. El ecualizador queda en pausa.",
        "Die Abstimmung von Sennheiser, unverändert. Der Equalizer ist aus.",
        "La taratura originale Sennheiser, intatta. L'equalizzatore è escluso.",
    ],
    DescEqualizer => [
        "Your curve below shapes the sound.",
        "Votre courbe ci-dessous façonne le son.",
        "Tu curva de abajo da forma al sonido.",
        "Deine Kurve unten formt den Klang.",
        "La tua curva qui sotto modella il suono.",
    ],
    DescPodcast => [
        "Voices up front, for podcasts, audiobooks and videos.",
        "Les voix en avant, pour les podcasts, livres audio et vidéos.",
        "Las voces delante, para pódcasts, audiolibros y vídeos.",
        "Stimmen im Vordergrund, für Podcasts, Hörbücher und Videos.",
        "Voci in primo piano, per podcast, audiolibri e video.",
    ],
    YourCurve => ["Your curve", "Votre courbe", "Tu curva", "Deine Kurve", "La tua curva"],
    Presets => ["Presets", "Préréglages", "Preajustes", "Voreinstellungen", "Preimpostazioni"],
    Custom => ["Custom", "Personnalisé", "Personalizado", "Benutzerdefiniert", "Personalizzato"],
    CustomHint => [
        "Drag a point up or down (±6 dB). Changes are sent to the headphones right away and switch them to Equalizer mode.",
        "Faites glisser un point vers le haut ou le bas (±6 dB). Les changements partent aussitôt vers le casque et passent en mode Égaliseur.",
        "Arrastra un punto hacia arriba o abajo (±6 dB). Los cambios se envían al momento y activan el modo Ecualizador.",
        "Ziehe einen Punkt nach oben oder unten (±6 dB). Änderungen gehen sofort an die Kopfhörer und aktivieren den Equalizer-Modus.",
        "Trascina un punto in alto o in basso (±6 dB). Le modifiche partono subito e attivano la modalità Equalizzatore.",
    ],
    Reset => ["Reset", "Réinitialiser", "Restablecer", "Zurücksetzen", "Ripristina"],
    EqSubtitle => [
        "A starting point you can refine with the curve.",
        "Un point de départ à affiner avec la courbe.",
        "Un punto de partida para afinar con la curva.",
        "Ein Ausgangspunkt, den du mit der Kurve verfeinern kannst.",
        "Un punto di partenza da rifinire con la curva.",
    ],
    BassBoost => ["Bass Boost", "Basses renforcées", "Graves potenciados", "Bass Boost", "Bassi potenziati"],
    BassBoostDesc => [
        "Adds weight to the low end, on top of your curve.",
        "Ajoute du corps dans le grave, en plus de votre courbe.",
        "Añade cuerpo a los graves, sobre tu curva.",
        "Gibt dem Bass mehr Fülle, zusätzlich zu deiner Kurve.",
        "Aggiunge corpo ai bassi, oltre alla tua curva.",
    ],
    PresetFlat => ["Flat", "Plat", "Plano", "Linear", "Piatto"],
    PresetBass => ["Bass", "Basses", "Graves", "Bass", "Bassi"],
    PresetWarm => ["Warm", "Chaleureux", "Cálido", "Warm", "Caldo"],
    PresetVocal => ["Vocal", "Voix", "Voces", "Stimmen", "Voci"],
    PresetBright => ["Bright", "Brillant", "Brillante", "Brillant", "Brillante"],
    PresetVShape => ["V-shape", "En V", "En V", "V-Kurve", "A V"],

    // ---- settings ------------------------------------------------------------------
    SecWearing => ["Wearing", "Port du casque", "Uso", "Tragen", "Indossare"],
    OnHead => ["On-head detection", "Détection du port", "Detección de uso", "Trageerkennung", "Rilevamento indossamento"],
    OnHeadDesc => [
        "The sensor that knows when you wear the headphones. Smart Pause depends on it.",
        "Le capteur qui sait quand vous portez le casque. La pause intelligente en dépend.",
        "El sensor que sabe cuándo llevas los auriculares. La pausa inteligente depende de él.",
        "Der Sensor, der erkennt, wann du die Kopfhörer trägst. Smart Pause hängt davon ab.",
        "Il sensore che sa quando indossi le cuffie. La pausa intelligente dipende da esso.",
    ],
    SmartPause => ["Smart Pause", "Pause intelligente", "Pausa inteligente", "Smart Pause", "Pausa intelligente"],
    SmartPauseDesc => [
        "Pauses music when you take the headphones off, and resumes when you put them back on.",
        "Met la musique en pause quand vous retirez le casque, et la relance quand vous le remettez.",
        "Pausa la música al quitarte los auriculares y la reanuda al volver a ponértelos.",
        "Pausiert die Musik, wenn du die Kopfhörer abnimmst, und setzt sie fort, wenn du sie wieder aufsetzt.",
        "Mette in pausa la musica quando togli le cuffie e la riprende quando le rimetti.",
    ],
    TouchControls => ["Touch controls", "Commandes tactiles", "Controles táctiles", "Touch-Bedienung", "Comandi touch"],
    TouchDesc => [
        "Swipes and taps on the right ear cup. Turn off to avoid accidental touches.",
        "Glissements et appuis sur l'écouteur droit. À désactiver pour éviter les fausses manipulations.",
        "Deslizamientos y toques en el auricular derecho. Desactívalos para evitar toques accidentales.",
        "Wischen und Tippen auf der rechten Ohrmuschel. Ausschalten, um versehentliche Berührungen zu vermeiden.",
        "Scorrimenti e tocchi sul padiglione destro. Disattivali per evitare tocchi involontari.",
    ],
    AutoOff => ["Auto power off", "Arrêt automatique", "Apagado automático", "Automatisch ausschalten", "Spegnimento automatico"],
    AutoOffDesc => [
        "Turns the headphones off after this long without a connection.",
        "Éteint le casque après ce délai sans connexion.",
        "Apaga los auriculares tras este tiempo sin conexión.",
        "Schaltet die Kopfhörer nach dieser Zeit ohne Verbindung aus.",
        "Spegne le cuffie dopo questo tempo senza connessione.",
    ],
    Never => ["Never", "Jamais", "Nunca", "Nie", "Mai"],
    Min15 => ["15 min", "15 min", "15 min", "15 Min.", "15 min"],
    Min30 => ["30 min", "30 min", "30 min", "30 Min.", "30 min"],
    Hour1 => ["1 h", "1 h", "1 h", "1 Std.", "1 h"],
    SecCalls => ["Calls", "Appels", "Llamadas", "Anrufe", "Chiamate"],
    AutoAnswer => ["Auto-answer calls", "Décrochage automatique", "Respuesta automática", "Anrufe automatisch annehmen", "Risposta automatica"],
    AutoAnswerDesc => [
        "Answers an incoming call when you put the headphones on.",
        "Décroche un appel entrant quand vous mettez le casque.",
        "Responde una llamada entrante al ponerte los auriculares.",
        "Nimmt einen eingehenden Anruf an, wenn du die Kopfhörer aufsetzt.",
        "Risponde a una chiamata in arrivo quando indossi le cuffie.",
    ],
    ComfortCall => ["Comfort Call", "Appels confort", "Llamada confort", "Comfort Call", "Chiamata comfort"],
    ComfortCallDesc => [
        "A more natural sound stage during calls.",
        "Une scène sonore plus naturelle pendant les appels.",
        "Un escenario sonoro más natural durante las llamadas.",
        "Eine natürlichere Klangbühne bei Anrufen.",
        "Una scena sonora più naturale durante le chiamate.",
    ],
    Sidetone => ["Sidetone", "Retour de voix", "Tono lateral", "Sidetone", "Sidetone"],
    SidetoneDesc => [
        "How much of your own voice you hear during calls.",
        "Combien vous entendez votre propre voix pendant les appels.",
        "Cuánto oyes tu propia voz durante las llamadas.",
        "Wie viel du von deiner eigenen Stimme bei Anrufen hörst.",
        "Quanto senti la tua voce durante le chiamate.",
    ],
    SecDevice => ["Headphones", "Casque", "Auriculares", "Kopfhörer", "Cuffie"],
    DeviceName => ["Name", "Nom", "Nombre", "Name", "Nome"],
    Model => ["Model", "Modèle", "Modelo", "Modell", "Modello"],
    Serial => ["Serial number", "Numéro de série", "Número de serie", "Seriennummer", "Numero di serie"],
    Address => ["Bluetooth address", "Adresse Bluetooth", "Dirección Bluetooth", "Bluetooth-Adresse", "Indirizzo Bluetooth"],
    Codec => ["Audio codec", "Codec audio", "Códec de audio", "Audio-Codec", "Codec audio"],
    Refresh => ["Refresh", "Actualiser", "Actualizar", "Aktualisieren", "Aggiorna"],
    ViewLog => ["View log", "Voir le journal", "Ver registro", "Protokoll ansehen", "Vedi registro"],
    SecApp => ["App", "App", "App", "App", "App"],
    Language => ["Language", "Langue", "Idioma", "Sprache", "Lingua"],
    SystemLanguage => ["System", "Système", "Sistema", "System", "Sistema"],
    Appearance => ["Appearance", "Apparence", "Apariencia", "Erscheinungsbild", "Aspetto"],
    ThemeSystem => ["System", "Système", "Sistema", "System", "Sistema"],
    ThemeLight => ["Light", "Clair", "Claro", "Hell", "Chiaro"],
    ThemeDark => ["Dark", "Sombre", "Oscuro", "Dunkel", "Scuro"],
    SecAbout => ["About", "À propos", "Acerca de", "Über", "Informazioni"],
    Version => ["Version", "Version", "Versión", "Version", "Versione"],
    Disclaimer => [
        "Unofficial, non-certified app. Not affiliated with, endorsed or certified by Sennheiser or Sonova.",
        "Application non officielle et non homologuée, ni affiliée ni approuvée par Sennheiser ou Sonova.",
        "App no oficial y no homologada, sin afiliación ni aprobación de Sennheiser ni de Sonova.",
        "Inoffizielle, nicht zertifizierte App, weder verbunden mit noch unterstützt von Sennheiser oder Sonova.",
        "App non ufficiale e non certificata, non affiliata né approvata da Sennheiser o Sonova.",
    ],
    Credits => [
        "Commands from the community's reverse engineering of the GAIA protocol (hushd, momentumctl, sennheiser-control, Gadgetbridge), checked on a real MOMENTUM 4.",
        "Commandes issues du travail de la communauté sur le protocole GAIA (hushd, momentumctl, sennheiser-control, Gadgetbridge), vérifiées sur un vrai MOMENTUM 4.",
        "Comandos del trabajo de la comunidad sobre el protocolo GAIA (hushd, momentumctl, sennheiser-control, Gadgetbridge), verificados en un MOMENTUM 4 real.",
        "Befehle aus der Community-Analyse des GAIA-Protokolls (hushd, momentumctl, sennheiser-control, Gadgetbridge), an einem echten MOMENTUM 4 geprüft.",
        "Comandi dal lavoro della comunità sul protocollo GAIA (hushd, momentumctl, sennheiser-control, Gadgetbridge), verificati su un vero MOMENTUM 4.",
    ],
    Trademarks => [
        "Sennheiser and MOMENTUM are trademarks of Sennheiser electronic SE & Co. KG. Licence GPL-3.0-or-later.",
        "Sennheiser et MOMENTUM sont des marques de Sennheiser electronic SE & Co. KG. Licence GPL-3.0-or-later.",
        "Sennheiser y MOMENTUM son marcas de Sennheiser electronic SE & Co. KG. Licencia GPL-3.0-or-later.",
        "Sennheiser und MOMENTUM sind Marken der Sennheiser electronic SE & Co. KG. Lizenz GPL-3.0-or-later.",
        "Sennheiser e MOMENTUM sono marchi di Sennheiser electronic SE & Co. KG. Licenza GPL-3.0-or-later.",
    ],
    Close => ["Close", "Fermer", "Cerrar", "Schließen", "Chiudi"],
    Log => ["Connection log", "Journal de connexion", "Registro de conexión", "Verbindungsprotokoll", "Registro di connessione"],
    CopyLog => ["Copy", "Copier", "Copiar", "Kopieren", "Copia"],
    Copied => ["Copied", "Copié", "Copiado", "Kopiert", "Copiato"],
    NoAck => [
        "The headphones didn't confirm the change.",
        "Le casque n'a pas confirmé le changement.",
        "Los auriculares no confirmaron el cambio.",
        "Die Kopfhörer haben die Änderung nicht bestätigt.",
        "Le cuffie non hanno confermato la modifica.",
    ],
    Lost => ["Connection lost. Reconnecting…", "Connexion perdue. Reconnexion…", "Conexión perdida. Reconectando…", "Verbindung verloren. Neu verbinden…", "Connessione persa. Riconnessione…"],

    // ---- menu bar ------------------------------------------------------------------
    MenuOpen => ["Open Momentum App", "Ouvrir Momentum App", "Abrir Momentum App", "Momentum App öffnen", "Apri Momentum App"],
    MenuQuit => ["Quit Momentum App", "Quitter Momentum App", "Salir de Momentum App", "Momentum App beenden", "Esci da Momentum App"],
    MenuNoDevice => ["No headphones connected", "Aucun casque connecté", "Ningún auricular conectado", "Keine Kopfhörer verbunden", "Nessuna cuffia connessa"],
}

pub fn preset_name(key: &str) -> &'static str {
    let k = match key {
        "flat" => T::PresetFlat,
        "bass" => T::PresetBass,
        "warm" => T::PresetWarm,
        "vocal" => T::PresetVocal,
        "bright" => T::PresetBright,
        "vshape" => T::PresetVShape,
        _ => T::Custom,
    };
    t(k)
}
