const translations=new Map(`Commande de lancement|Launch command
Langue|Language
Serveur local|Local server
Connexion|Connecting
Copier l’URL API|Copy API URL
Interface web ↗|Web UI ↗
Exporter la configuration|Export configuration
Exporter la configuration JSON (Ctrl+E)|Export JSON configuration (Ctrl+E)
Démarrer|Start
▶  Démarrer|▶  Start
■  Arrêter|■  Stop
Arrêt…|Stopping…
Démarrage…|Starting…
Arrêté|Stopped
Prêt|Ready
Chargement|Loading
Configuration du serveur|Server settings
Tout|All
Journal du serveur|Server log
Journal|Log
Requêtes|Requests
Alertes|Warnings
Reprendre|Resume
Modèles|Models
Annuler|Cancel
Enregistrer|Save
Enregistrer et démarrer|Save and start
Continuer|Continue
Nom du profil|Profile name
Opération impossible.|Operation failed.
Configuration valide · serveur inchangé|Valid configuration · server unchanged
Réglages enregistrés|Settings saved
Profils mis à jour|Profiles updated
Démarrage demandé|Start requested
Arrêt demandé|Stop requested
Modèle chargé|Model loaded
Adresse API copiée|API URL copied
Dernière session|Last session
Génération|Generation
Lecture|Prefill
Cache VRAM|VRAM cache
Experts RAM|Experts in RAM
Experts SSD|Experts on SSD
Débit récent|Recent throughput
Performances|Performance
Débit instantané|Current throughput
Au repos|Idle
Génération moyenne|Average generation
Lecture moyenne|Average prefill
Entrée du modèle|Model input
Brouillons retenus|Accepted drafts
Mémoire et experts|Memory and experts
VRAM utilisée|VRAM used
Experts en RAM|Experts in RAM
Budget automatique|Automatic budget
Experts sur SSD|Experts on SSD
Lecture à la demande|Read on demand
Mémoire système|System memory
RAM disponible|Available RAM
En cours|In progress
Dernière|Latest
Âge|Age
Entrée|Input
Sortie|Output
1er token|First token
Acceptés|Accepted
En attente de la première requête|Waiting for the first request
Aucune ligne à afficher.|No log entries.
Profil actif|Active profile
Personnalisé|Custom
Arrêtez le serveur pour modifier ses réglages.|Stop the server to change its settings.
Chargé|Loaded
Chargement…|Loading…
Échec|Failed
Disponible|Available
Charger|Load
Réglages de lancement|Launch settings
Contexte|Context
Cache KV|KV cache
Oui|Yes
Non|No
Dynamique|Dynamic
Brouillons|Draft tokens
Prédicteur|Drafter
Vecteur Qwen4|Qwen4 vector
Experts résidents|Resident experts
RAM · Gio|RAM · GiB
Points de reprise · Mio|Checkpoints · MiB
Conversations · Mio|Conversations · MiB
Réserve VRAM · Mio|VRAM reserve · MiB
Modèle|Model
Moteur|Engine
Serveur|Server
Par défaut|Default
Nombre, true ou false|Number, true or false
Rétablir la valeur par défaut de Basalt|Restore the Basalt default
Indiquez un nombre, true ou false.|Enter a number, true or false.
Valeur numérique invalide.|Invalid number.
Contexte et cache KV|Context and KV cache
Fenêtre de contexte|Context window
4 096 à 1 048 576 tokens|4,096 to 1,048,576 tokens
Format du cache|Cache format
NVFP4 réduit la mémoire du cache|NVFP4 reduces cache memory use
Désactivée|Off
Décodage spéculatif|Speculative decoding
Jetons proposés|Draft tokens
0 désactive la spéculation|0 disables speculation
Prédicteur Qwen4|Qwen4 drafter
Le mode auto privilégie DFlash2|Auto prefers DFlash2
Automatique|Automatic
Mémoire|Memory
Conserver les experts en RAM|Keep experts in RAM
Budget RAM · Gio|RAM budget · GiB
0 pour le choix automatique|0 for automatic sizing
0 ou de 256 à 32 768|0 or 256 to 32,768
Cache des conversations · Mio|Conversation cache · MiB
0 désactive le cache disque|0 disables disk caching
0 ou de 256 à 8 192|0 or 256 to 8,192
Pilotage et serveur|Control and server
Vecteur de contrôle|Control vector
Qwen4 · projection des couches 1 à 39|Qwen4 · projection on layers 1 to 39
Fichier du vecteur|Vector file
Chemin absolu du fichier GGUF|Absolute path to the GGUF file
Dossier Basalt-Ada|Basalt-Ada folder
Contient bin et models|Contains bin and models
Port local|Local port
127.0.0.1 uniquement|127.0.0.1 only
Fichier de clé API|API key file
Chemin facultatif, jamais la clé elle-même|Optional path, never the key itself
Lister|Scan
Rechercher les modèles|Scan for models
512 K pour les documents volumineux et les longues sessions.|512 K for large documents and long sessions.
256 K pour le code et les tâches courantes.|256 K for coding and everyday tasks.
Contexte plus court pour limiter la mémoire nécessaire.|Shorter context to reduce memory use.
Essentiel|Basics
Avancé|Advanced
Rechercher un réglage|Search settings
Rechercher un réglage…  Ctrl+F|Search settings…  Ctrl+F
Catégorie|Category
Général|General
Personnalisés|Customized
Affiche les réglages généraux modifiés et les options supplémentaires que vous avez définies.|Show modified general settings and extra options you have set.
Vérifier la configuration|Check configuration
Vérifie la configuration avec Basalt, sans enregistrer ni démarrer le serveur.|Validate with Basalt without saving or starting the server.
Aucun réglage trouvé.|No matching settings.
Effacer les filtres|Clear filters
Modèle absent du dossier|Model missing from folder
Profils rapides|Quick profiles
Ces profils réservent un budget de 8 Gio de RAM aux experts. Adaptez-le à la mémoire disponible.|These profiles budget 8 GiB of RAM for experts. Adjust to available memory.
Profils personnels et variante UD K8V5. Les profils personnels conservent le modèle sélectionné.|Personal profiles and the UD K8V5 variant. Personal profiles keep the selected model.
Autres profils|Other profiles
Créer un profil…|Create profile…
Réinitialiser|Reset
Supprimer|Delete
Choisissez les fichiers à servir. Avec plusieurs modèles, le client doit préciser lequel utiliser.|Choose which files to serve. With multiple models, the client must specify which one to use.
Introuvable|Missing
Aucun modèle .basalt dans le dossier models.|No .basalt model in the models folder.
Prochain démarrage|Next launch
Aucun modèle sélectionné|No model selected
Sélectionnez un modèle.|Select a model.
Arrêter Basalt Ada ?|Stop Basalt Ada?
Les requêtes en cours seront interrompues. Le serveur local et son moteur seront arrêtés.|Active requests will be interrupted. The local server and its engine will stop.
Arrêter|Stop
Enregistrer un profil|Save profile
Un profil du même nom sera remplacé. Les modèles et le dossier restent inchangés.|This replaces any profile with the same name. Models and folder stay unchanged.
Réinitialiser le profil ?|Reset profile?
Supprimer le profil ?|Delete profile?
Confirmer|Confirm`.split('\n').map(row=>row.split('|')));
const englishHelp=__ENGLISH__;
for(const [key,pair] of Object.entries(englishHelp)){
 pair.forEach((value,i)=>translations.set(aide[key][i],value));
}
const basicHelp={
 maxContext:"Maximum tokens for the conversation and reply. Use 256 K for speed or 512 K for large documents. Memory grows with the text actually read.",
 kv:"NVFP4 reduces memory use. INT8 keeps more precision. K8V4 is incompatible with the control vector.",
 vision:"Dynamic processes images on demand. Turn off for text only to save memory.",
 spec:"Tokens proposed per step. We tested 8. Zero disables speculation. Higher values may reduce throughput.",
 drafter:"MTP uses the model’s own prediction module. DFlash2 uses a separate drafter in the bundle. The main model verifies proposals. Profiles were tested with MTP.",
 residentExperts:"Keep frequently used experts in RAM to reduce SSD reads. Enable to use the RAM budget.",
 residentBudgetGib:"Expert RAM limit in GiB. Profiles suggest 8 GiB. Reduce if other apps need RAM. Zero lets Basalt choose.",
 checkpointPoolMib:"RAM for conversation checkpoints. Larger pools reduce recomputation but leave less memory for experts. Zero selects automatically.",
 conversationCacheMib:"Disk cache for resuming sessions. May store conversation data locally. 16,384 MiB equals 16 GiB. Zero disables it.",
 vramReserveMib:"GPU memory to keep free. Profiles suggest 400 MiB. Increase for graphics applications. Zero restores the engine default.",
 useControlVector:"Apply the selected GGUF vector to layers 1 to 39 of compatible Qwen4 models. This affects replies. Turn off for the original model behavior.",
 controlVectorFile:"Full path to the projection vector GGUF, separate from the .basalt model.",
 installDir:"Installation folder containing bin and models. Click Scan after changing it to find bundles.",
 port:"Local API and web UI port. Update your clients after changing it. The launcher defaults to 8082.",
 apiKeyFile:"Absolute path to the local API key file. Leave blank for no key. Never paste the secret here."
};
for(const [k,v] of Object.entries(basicHelp))translations.set(tips[k],v);
const choicesHelp={
 kv:{nvfp4:"Saves memory for experts and speeds up long prompts.",int8:"8-bit cache for precision. Leaves less memory for experts with long contexts.",k8v5:"8-bit keys and 5-bit values. Less compression than NVFP4 for UD.",k8v4:"8-bit keys and 4-bit values. Disable the incompatible NHT vector in Advanced first.",fp16:"High precision and high memory use. Reduce context and check GPU capacity."},
 vision:{cpu:"Processes images on the CPU. Slower, with lower GPU memory use.",dynamic:"Recommended for text and images. Requires a vision projector in the model.",off:"Text only. Image analysis is disabled."},
 drafter:{mtp:"Recommended for the tested profiles. The model verifies tokens proposed by the MTP module.",auto:"Let Basalt choose a drafter from the model file.",dflash2:"Use DFlash2 block prediction if included in the bundle.",dmtp:"Hybrid DMTP prediction. Requires a DMTP section, absent from both tested bundles."}
};
for(const [k,options] of Object.entries(choicesHelp))for(const [v,t] of Object.entries(options))translations.set(optionHelp[k][v],t);

const errorRules=Object.entries(__ERRORS__).map(([fr,en])=>[
 new RegExp('^'+fr.split(/\{[^}]*\}/).map(t=>t.replace(/[.*+?^$()|[\]\\]/g,'\\$&')).join('(.*?)')+'$','s'),en
]);
function translateText(t){
 if(translations.has(t))return translations.get(t);
 for(const prefix of ['Aide · ','Réinitialiser '])if(t.startsWith(prefix))return (prefix==='Aide · '?'Help · ':'Reset ')+translateText(t.slice(prefix.length));
 return t.replace(/^Serveur local · /,'Local server · ').replace(/^Configuration exportée dans /,'Configuration exported to ')
 .replace(/^Basalt officiel/,'Official Basalt').replace(/^Perso (\d+K · )/,'Custom $1')
 .replace('Pour les tâches courantes avec lecture rapide.','Fast prefill for everyday tasks.')
 .replace('Pour les gros documents ou les conversations longues.','For large documents or long conversations.')
 .replace('Sélectionne ce modèle et remplace les options avancées par celles du profil.','Selects this model and replaces advanced options with the profile settings.')
 .replace(/^Autres profils /,'Other profiles ').replace(/^Avant · /,'Previous · ')
 .replace(/^(\d+) réglage(s?)$/,'$1 setting$2').replace(/^(\d+) modification(s?) en attente$/,'$1 pending change$2')
 .replace(/^(\d+) sélectionnés?$/,'$1 selected').replace(/^(\d+) configurés?$/,'$1 configured')
 .replace(/^(\d+) option(s?) avancées? actives?$/,'$1 active advanced option$2')
 .replace(/^Dernier budget RAM réduit à /,'Last RAM budget reduced to ').replace(/^Experts RAM /,'Experts in RAM ')
 .replace(/désactivé(?:e|s)?/g,'off').replace(/désactivée/g,'off').replace('dynamique','dynamic')
 .replace('RAM disponible','Available RAM').replace(/\bGio\b/g,'GiB').replace(/\bMio\b/g,'MiB')
 .replace(' en attente',' queued').replace(' tokens produits',' tokens generated').replace(' en cache',' cached')
 .replace('GPU actif à','GPU utilization').replace('Cache experts','Expert cache').replace('Budget réduit à','Budget reduced to')
 .replace(' · génération',' · generating').replace(' · lecture',' · prefill').replace(' · libre',' · idle').replace(' · Contexte',' · Context')
 .replace(/^Requêtes ·/,'Requests ·').replace(' alerte(s) du moteur',' engine warning(s)').replace(' processus',' process(es)').replace('/pas','/step')
 .replace(/^(Chargé|Chargement…|Échec|Disponible) /,(_,k)=>translations.get(k)+' ');
}
function localize(t){
 if(document.documentElement.lang!=='en')return t;
 return t.replace(/^(\s*)(.*?)(\s*)$/s,(_,start,body,end)=>start+translateText(body)+end);
}
function localError(t){
 if(document.documentElement.lang!=='en')return t;
 for(const [pattern,en] of errorRules){
  const match=pattern.exec(t);
  if(match){let i=0;return en.replace(/\{[^}]*\}/g,()=>match[++i].replace(/^ ou zéro$/,' or zero'))}
 }
 return t;
}
// Retain original strings on live nodes so switching never rebuilds input controls.
const originals=new WeakMap();
function translateNode(node){
 if(node.nodeType===3){
  if(node.parentElement?.closest('script,style,code,#currentFile,#tip,#log')&&node.nodeValue!=='Aucune ligne à afficher.')return;
  const raw=originals.get(node)??node.nodeValue;
  const next=localize(raw);
  if(next!==node.nodeValue){originals.set(node,raw);node.nodeValue=next}
 }else if(node.nodeType===1&&!node.matches('script,style')){
  const attrs=originals.get(node)||{};
  for(const key of ['data-tip','aria-label','title','placeholder']){
   if(!node.hasAttribute(key))continue;
   const val=node.getAttribute(key);
   const raw=attrs[key]??val,next=localize(raw);
   if(next!==val){attrs[key]=raw;originals.set(node,attrs);node.setAttribute(key,next)}
  }
  node.childNodes.forEach(translateNode);
 }
}
function applyLanguage(lang){
 document.documentElement.lang=lang;
 hideHelp();
 document.querySelectorAll('[data-lang]').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.lang===lang)));
 translateNode(document.body);
 if(stopped)filterAdvanced();
}
$('languages').onclick=e=>{
 const lang=e.target.dataset.lang;
 if(lang&&lang!==document.documentElement.lang)send('language',{lang});
};
applyLanguage('__LANG__');
new MutationObserver(records=>{
 if(document.documentElement.lang==='en')for(const record of records)record.addedNodes.forEach(translateNode);
}).observe(document.body,{childList:true,subtree:true});

