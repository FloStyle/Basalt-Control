# Basalt Control

Le lanceur Rust fonctionne avec Windows, WebView2 et une installation de Basalt-Ada. Il ne consulte aucun profil DeepSeek Harness et ne synchronise aucun réglage avec ce logiciel. Ouvrir ou fermer le panneau laisse le serveur dans son état actuel.

## Première utilisation

Placez le lanceur dans le dossier contenant `bin/basalt.exe` et `models`, ou indiquez ce dossier avec la variable `BASALT_HOME`. À défaut, le lanceur propose `%LOCALAPPDATA%\Basalt-Ada`. Vous pouvez aussi choisir le dossier dans **Avancé**, cliquer sur **Lister**, puis sélectionner un profil et enregistrer. Les paramètres déjà enregistrés sont prioritaires. Le sélecteur FR/EN conserve la langue dans `language.txt` sous `%LOCALAPPDATA%\BasaltControl`.

Le dépôt contient uniquement le lanceur. Installez séparément Basalt-Ada et les modèles. Gardez les exports, les journaux, les clés et les profils personnels hors du dépôt. Un export peut contenir des chemins absolus et des valeurs personnalisées.

## Profils Qwen4

À l’ouverture, le lanceur utilise le fichier local de chaque compte Windows, `%LOCALAPPDATA%\BasaltControl\settings-qwen4.json`. Si ce fichier manque, il le crée automatiquement. Il reprend en priorité les paramètres compatibles de l’ancien fichier `settings.json` du même dossier et laisse l’original intact. Pour un nouvel utilisateur sans réglages, il génère les valeurs initiales. L’ouverture ne remplace jamais un fichier existant, même illisible. Le profil par défaut est Basalt officiel 512K · NVFP4 si le fichier officiel est détecté au premier lancement. Choisir un profil Basalt officiel ou UD v3.5 sélectionne automatiquement le modèle correspondant. Les cinq profils Qwen4 utilisent MTP, huit jetons proposés et la vision dynamique. Les fichiers de réglages sont séparés, le serveur, son journal et son port restent communs.

## Essentiel et Avancé

Essentiel présente les six réglages courants et les profils rapides. Survolez un réglage ou placez le focus sur son bouton ? pour consulter son aide. Échap ferme l’aide.

Avancé ajoute les paramètres locaux et un catalogue de 138 options de configuration du modèle, du moteur et du serveur. Ctrl+F ouvre la recherche. Les valeurs non renseignées conservent le comportement du moteur. La flèche de réinitialisation retire une option. Le filtre Personnalisés montre les options supplémentaires renseignées et les changements des champs généraux avancés.

Le bouton Vérifier la configuration appelle le contrôle local sans lancer le serveur. Les paramètres avancés font partie des profils enregistrés. Choisir un profil rapide rétablit les options de ce profil. Les réglages réseau restent locaux. Les commandes de diagnostic internes, les exécutables de substitution et les réglages de publication réseau sont hors de ce catalogue.

## Utilisation

- **Enregistrer** conserve les réglages et profils dans `%LOCALAPPDATA%\BasaltControl\settings-qwen4.json`. Le dernier relevé utilise `last-run.json` dans le même dossier.
- **Ctrl+E** ou **Exporter la configuration** ouvre la boîte de dialogue Windows. Serveur arrêté, le JSON reprend même les modifications en cours. Les modèles utilisent des chemins absolus. Le fichier ne contient pas la clé API. Adapter les chemins pour une autre machine.
- **Démarrer** prépare `basalt-control-config.json` dans le dossier Basalt, puis lance son exécutable. Le journal est `server-control.log`. Le cache du moteur reste sous `home` dans le dossier Basalt.
- **Interface web** ouvre la page de Basalt lorsque le service est disponible. **Arrêter** interrompt les requêtes en cours après confirmation. Les applications qui utilisent le même port voient le même serveur.

## Compilation et vérification

Utiliser Rust MSVC et le SDK Windows. Depuis ce dossier, exécuter `cargo test --release --locked` puis `cargo build --release --locked`.

- `BasaltControl.exe --self-test` vérifie la fenêtre WebView2 en arrière-plan avec le serveur arrêté.
- `BasaltControl.exe --export-config <nouveau-fichier.json>` exporte les paramètres enregistrés sans démarrage et sans écraser un fichier existant.

Interface adaptée de DSH Basalt Control. La notice MIT est conservée dans LICENSE.



## Distribution Windows

Pour masquer le chemin du profil Windows dans les diagnostics Rust, utilisez PowerShell depuis le dossier du projet. Vérifiez le binaire avant chaque publication, en particulier si Cargo ou le projet se trouvent hors du profil Windows.

```powershell
$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=/build"
cargo build --release --locked
```

Publiez uniquement le fichier BasaltControl.exe de la compilation vérifiée comme pièce jointe d’une version. Le dépôt exclut les exécutables et les données locales. Avant le premier commit, vérifiez aussi le nom et l’adresse de publication configurés dans Git.
