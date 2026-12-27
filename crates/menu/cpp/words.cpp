#include "words.h"

#include "menu/words.h"

namespace {
const rmenu::Phrase kWords[] = {
    {"Recompiled for PC", "Recompilado para PC", "Recompilé pour PC", "Für den PC rekompiliert", "Ricompilato per PC"},
    // recomplauncher.json
    {"Your copy of the game, from any region (.wbfs, .iso, .rvz, .wia or .ciso)",
     "Tu copia del juego, de cualquier región (.wbfs, .iso, .rvz, .wia o .ciso)",
     "Votre copie du jeu, de n'importe quelle région (.wbfs, .iso, .rvz, .wia ou .ciso)",
     "Deine Kopie des Spiels, aus jeder Region (.wbfs, .iso, .rvz, .wia oder .ciso)",
     "La tua copia del gioco, di qualsiasi regione (.wbfs, .iso, .rvz, .wia o .ciso)"},
    {"Language", "Idioma", "Langue", "Sprache", "Lingua"},
    {"The game's texts and voices, from its next start.", "Los textos y las voces del juego, desde la próxima vez que se abra.",
     "Les textes et les voix du jeu, à son prochain démarrage.", "Texte und Stimmen des Spiels, ab dem nächsten Start.",
     "I testi e le voci del gioco, dal prossimo avvio."},
    {"Japanese", "Japonés", "Japonais", "Japanisch", "Giapponese"},
    {"Korean", "Coreano", "Coréen", "Koreanisch", "Coreano"},
    {"System's", "El del sistema", "Celle du système", "Wie das System", "Quella del sistema"},
    {"From the game's next start.", "Desde la próxima vez que se abra el juego.", "Au prochain démarrage du jeu.", "Ab dem nächsten Start des Spiels.",
     "Dal prossimo avvio del gioco."},
    {"Picture", "Imagen", "Image", "Bild", "Immagine"},
    {"Full screen", "Pantalla completa", "Plein écran", "Vollbild", "Schermo intero"},
    {"Resolution", "Resolución", "Résolution", "Auflösung", "Risoluzione"},
    {"The height the game is drawn at. 480 is the Wii's.", "La altura a la que se dibuja el juego. 480 es la de la Wii.",
     "La hauteur à laquelle le jeu est dessiné. 480 est celle de la Wii.", "Die Höhe, in der das Spiel gezeichnet wird. 480 ist die der Wii.",
     "L'altezza a cui viene disegnato il gioco. 480 è quella della Wii."},
    {"Smooth edges", "Suavizar bordes", "Lisser les contours", "Kantenglättung", "Bordi levigati"},
    {"Anti-aliasing: samples taken for each pixel. From the game's next start.",
     "Antialiasing: muestras que se toman por píxel. Desde la próxima vez que se abra el juego.",
     "Anticrénelage : échantillons pris par pixel. Au prochain démarrage du jeu.",
     "Antialiasing: Abtastungen pro Pixel. Ab dem nächsten Start des Spiels.",
     "Anti-aliasing: campioni presi per ogni pixel. Dal prossimo avvio del gioco."},
    {"What the game has not saved is lost.", "Lo que el juego no haya guardado se pierde.", "Ce que le jeu n'a pas enregistré est perdu.",
     "Was das Spiel nicht gespeichert hat, geht verloren.", "Ciò che il gioco non ha salvato va perso."},
    {"Sharp textures at an angle", "Texturas nítidas de lado", "Textures nettes de biais", "Scharfe Texturen im Winkel", "Texture nitide di lato"},
    {"Anisotropic filtering: the ground and the walls seen from the side.", "Filtro anisótropo: el suelo y las paredes vistos de lado.",
     "Filtrage anisotrope : le sol et les murs vus de côté.", "Anisotrope Filterung: Boden und Wände von der Seite gesehen.",
     "Filtro anisotropico: il suolo e le pareti visti di lato."},
    {"Vertical sync", "Sincronización vertical", "Synchronisation verticale", "Vertikale Synchronisation", "Sincronizzazione verticale"},
    {"More frames a second", "Más imágenes por segundo", "Plus d'images par seconde", "Mehr Bilder pro Sekunde", "Più immagini al secondo"},
    {"Draws pictures between the game's own. The game's speed does not change.",
     "Dibuja imágenes entre las del juego. La velocidad del juego no cambia.",
     "Dessine des images entre celles du jeu. La vitesse du jeu ne change pas.",
     "Zeichnet Bilder zwischen denen des Spiels. Die Spielgeschwindigkeit ändert sich nicht.",
     "Disegna immagini tra quelle del gioco. La velocità del gioco non cambia."},
    {"Sound", "Sonido", "Son", "Ton", "Audio"},
    {"Volume", "Volumen", "Volume", "Lautstärke", "Volume"},
    // the set-up (what `--prepare` prints)
    {"Reading your copy", "Leyendo tu copia", "Lecture de votre copie", "Deine Kopie wird gelesen", "Lettura della tua copia"},
    {"Copying the game's files", "Copiando los ficheros del juego", "Copie des fichiers du jeu", "Die Spieldateien werden kopiert",
     "Copia dei file del gioco"},
    {"Translating the game's code", "Traduciendo el código del juego", "Traduction du code du jeu", "Der Code des Spiels wird übersetzt",
     "Traduzione del codice del gioco"},
    {"Downloading the Rust compiler", "Descargando el compilador de Rust", "Téléchargement du compilateur Rust",
     "Der Rust-Compiler wird heruntergeladen", "Download del compilatore Rust"},
    {"Compiling the game's code", "Compilando el código del juego", "Compilation du code du jeu", "Der Code des Spiels wird kompiliert",
     "Compilazione del codice del gioco"},
    {"Ready", "Listo", "Prêt", "Fertig", "Pronto"},
    {"One folder for each mod, as Riivolution has it on its SD card. The code of a mod is not applied.",
     "Una carpeta por mod, como la tiene Riivolution en su tarjeta SD. El código de un mod no se aplica.",
     "Un dossier par mod, comme Riivolution l'a sur sa carte SD. Le code d'un mod n'est pas appliqué.",
     "Ein Ordner pro Mod, wie Riivolution ihn auf seiner SD-Karte hat. Der Code einer Mod wird nicht angewendet.",
     "Una cartella per ogni mod, come Riivolution la ha nella sua scheda SD. Il codice di una mod non viene applicato."},
};
}  // namespace

void AddGameWords() {
    static const bool added = (rmenu::AddPhrases(kWords), true);
    (void)added;
}
