> La version de référence est la version anglaise ([usage-gui.md](usage-gui.md)) ; cette traduction la suit.

# Utiliser l'application de bureau (Windows 10/11)

Lancez **RV RSMF** depuis le menu Démarrer (programme d'installation) ou double-cliquez sur `rv-rsmf-gui.exe`
(zip portable). Aucun autre logiciel n'est nécessaire ; l'application fonctionne aussi sur des machines virtuelles
sans pilote graphique (rendu logiciel).

![Fenêtre principale](images/gui-main.png)

## Mode d’emploi (aide intégrée)

Le bouton **Mode d'emploi**, à droite dans la barre supérieure, ouvre le guide de conversion dans la fenêtre. Il présente les étapes, les champs et boutons dans l’ordre du formulaire, ainsi que l’emplacement des sorties. Survolez une commande pour lire sa description. Un astérisque indique que les éléments de preuve, le choix des algorithmes de hachage et le dossier de sortie sont obligatoires. L'affaire détermine automatiquement le dossier de sortie. L’aperçu met en évidence le fuseau horaire ou l’ordre des dates lorsqu’une valeur est nécessaire.

Cliquez sur **Fermer** ou appuyez sur Échap pour fermer le panneau. **Ouvrir le guide** ouvre le guide rapide installé dans la langue de l’interface si le fichier est disponible. Le journal d’audit de l’exécution suivante inclut les actions d’aide déjà effectuées (`ui_help_opened`, `ui_help_guide_opened`, `ui_help_closed`).

```mermaid
flowchart LR
    A["Ouvrir l’aide"] --> B["Consulter les étapes, les commandes et les sorties"]
    B --> C["Ouvrir le guide installé"]
    B --> D["Revenir au formulaire"]
```

Le parcours des dossiers ignore les liens symboliques, les jonctions et les fichiers spéciaux. L'avertissement et le rapport statistique indiquent leur nombre. L'application cite jusqu'à trois exemples et `audit.jsonl` consigne chaque entrée ignorée. Pendant une exécution, la fenêtre ignore les fichiers et dossiers déposés et affiche un avis. Si le traitement s'arrête de façon inattendue, l'application marque l'exécution comme échouée. Son dossier est incomplet.

## Déroulement

```mermaid
flowchart TD
    A["1 · Éléments de preuve<br/>Ajouter des fichiers… / Ajouter un dossier… / glisser-déposer / saisir un chemin"] --> B
    B["2 · Algorithmes d'empreinte<br/>cochez 1 ou 2 (une troisième case est désactivée)"] --> C
    C["3 · Rapports<br/>langue · dossier de sortie · expert · référence du dossier"] --> D
    D["Lancer l'analyse"] --> E{"En cours"}
    E -->|barre de progression, écoulé, restant| E
    E -->|Annuler| F["Rapports partiels + run_cancelled dans le journal"]
    E -->|terminé| G["Ouvrir le rapport · Ouvrir le dossier des journaux"]
```

## La fenêtre

| Zone | Ce qu'elle fait |
| --- | --- |
| **1. Éléments de preuve** | *Ajouter des fichiers…* et *Ajouter un dossier…* ouvrent les sélecteurs de Windows. Vous pouvez aussi glisser des fichiers ou des dossiers sur la fenêtre (ou sur l'icône de `rv-rsmf-gui.exe` avant son lancement), ou coller un chemin et appuyer sur Entrée. *Inclure les sous-dossiers* est coché par défaut. Retirez une entrée avec **x**. |
| **2. Algorithmes d'empreinte** | Cochez-en un ou deux. Quand deux sont cochés, les autres sont désactivés ; on ne peut pas décocher le dernier. |
| **3. Rapports** | Langue (English, Español, Français, ou les trois ; celle de l'interface tant que vous n'en choisissez pas), dossier de sortie (jamais dans un dossier de preuves), nom de l'expert (par défaut votre utilisateur Windows), référence du dossier facultative. |
| **Export de discussion** (dans la section 1) | La façon de lire les exports, comme avec `rv-rsmf preview` et `convert` : *Source* (détectée, ou imposée), *Fuseau horaire de l'appareil* (obligatoire pour WhatsApp et CSV), *Ordre des dates* (obligatoire quand toutes les dates se lisent dans les deux sens), *Détenteur*, *Profil CSV* et *Fichier de correspondance CSV* (affichés pour les entrées CSV) et *Nom de la plateforme*. **Aperçu** lit les exports avec ces réglages sans rien écrire ; un réglage que l'aperçu déclare nécessaire est encadré en orange et marqué *obligatoire*. |
| **4. Confiance** | *Fiche de possession* (Colombie / France) pour la fiche de traçabilité, *Horodatage de confiance* : *Le demander (n'envoie qu'une empreinte au serveur)*, coché par défaut ; *Adresse de la TSA* est modifiable, et *Certificat de signature (.p12/.pfx)* avec *Parcourir…* pour choisir votre `.p12`/`.pfx`, et son mot de passe (gardé en mémoire uniquement, jamais journalisé), pour que chaque PDF soit signé. |
| **Langue de l'interface** | Sélecteur en haut à droite : English, Español, Français. Change immédiatement tous les libellés ; indépendant de la langue des rapports. |
| **Lancer l'analyse / Annuler** | Lancer est actif dès qu'un élément est ajouté. Pendant une exécution, les réglages sont verrouillés et le bouton devient *Annuler*. Fermer la fenêtre pendant une exécution l'annule aussi : la fenêtre reste ouverte jusqu'à ce que les rapports partiels et le journal d'audit soient complets (une demande d'horodatage en cours peut prendre jusqu'à 15 secondes, et un fichier sur un stockage qui ne répond pas, davantage). Si l'exécution elle-même échoue ou si le journal de l'affaire ne peut pas être complété, l'erreur s'affiche et il faut refermer la fenêtre. Si l'annulation interrompt l'enregistrement avec rv-hashinv, l'exécution de rv-hashinv reste inachevée (sans `run_finished` dans son journal d'audit) et rv-rsmf affiche l'erreur avant de commencer son propre journal d'audit. |
| **Progression** | Barre selon les octets traités, `fichiers traités / total`, temps écoulé (toujours en mouvement) et temps restant estimé. Le fichier en cours de lecture s'affiche en dessous. |
| **Résultat** | Nombre par gravité, chaque constatation de gravité élevée ou moyenne avec son fichier, l'état de l'horodatage et le dossier des journaux. Les erreurs et les constatations élevées ou moyennes de l'enregistrement par RV HashInv sont affichées au-dessus, même si l'exécution elle-même échoue : ouvrez le rapport des empreintes. **Ouvrir le rapport** (page des statistiques dans votre langue) et **Ouvrir le dossier des journaux**. |

## Dossier de l'affaire

Renseignez **Dossier de l'affaire** dans la section 1 pour travailler dans un dossier d'affaire partagé (voir
[case-folder.md](case-folder.md)). Pour un nouveau dossier, renseignez aussi **Référence du dossier** (et la
juridiction de la fiche de traçabilité) : elles sont écrites une seule fois dans `case.json`. Tant qu'un dossier de
l'affaire est défini, le **Dossier de sortie** affiche `<case>/runs/rv-rsmf/<RUN-ID>` et n'est pas modifiable, et
vous pouvez lancer sans ajouter d'élément (chaque élément enregistré est examiné). Après l'exécution, le panneau des
résultats liste l'**identifiant** de chaque élément (E0001…) et son état (enregistré, vérifié, divergence, absent du
registre). Le changement est audité comme `ui_case_dir_changed`.

RV Hub ouvre l'application avec le dossier de l'affaire déjà renseigné : `rv-rsmf-gui.exe --case-dir <CASE> [FILES...]`
(ou `--case-dir=<CASE>`). Le journal d'audit commence alors par `ui_case_dir_from_launcher` (le chemin et `at_utc`) ;
un `--case-dir` sans dossier est ignoré, signalé dans la fenêtre et journalisé sous `ui_launch_argument_ignored`.

## Ce que la GUI consigne

Vos choix font partie de la trace des éléments de preuve. Avant le début de l'exécution, la GUI les inscrit dans le
journal d'audit :

| Action | Consignée sous |
| --- | --- |
| Ajouter / retirer un élément | `ui_input_added`, `ui_input_removed` |
| Modifier la sélection d'empreintes | `ui_hash_selection_changed` |
| Modifier la langue / les sous-dossiers | `ui_language_changed`, `ui_recursive_changed` |
| Ouverte par RV Hub avec `--case-dir` | `ui_case_dir_from_launcher`, `ui_case_dir_changed` (ou `ui_launch_argument_ignored`) |
| Clic sur Lancer | `ui_start_clicked` (réglages finaux) |
| Clic sur Annuler | `item_cancelled` si le traitement d'un fichier est interrompu, `run_cancelled` si le calcul des empreintes ou la conversion est interrompu, puis `run_finished` si les rapports et le journal sont complets |
| Fermer la fenêtre pendant une exécution | `item_cancelled` si le traitement d'un fichier est interrompu, `run_cancelled` si le calcul des empreintes ou la conversion est interrompu, puis `run_finished` si les rapports et le journal sont complets |

Les erreurs pendant l'exécution apparaissent sous **Avertissements** et dans le journal sous `item_error`.
Les messages de validation affichés *avant* une exécution (p. ex. « Add at least one file or folder ») ne sont pas
journalisés, car aucune exécution — et donc aucun journal — n'existe encore.

## Mêmes résultats que la ligne de commande

La GUI appelle le même moteur que `rv-rsmf convert`. Une exécution dans la GUI avec les mêmes éléments, les mêmes
algorithmes et la même langue donne des empreintes et des constatations identiques ; `environment.json` consigne
`"frontend": "gui"` et les réglages utilisés.
