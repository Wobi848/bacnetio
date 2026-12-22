// Les guides de l'aide en français (docs/concept-help.md). Same guides and steps as en.js.
// Draft until someone from the trade has reviewed it (docs/concept-languages.md).

export default {
  find: {
    title: "Trouver les appareils",
    intro: "BACnetIO envoie un Who-Is et interroge aussi les adresses du réseau une par une, pour trouver même les appareils qui ne répondent pas à un Who-Is.",
    steps: [
      "Raccordez cet appareil au réseau de l'installation.",
      "Ouvrez {btn:side.searchSettings} dans le volet de navigation et choisissez l'{btn:adapter.title} qui mène à l'installation.",
      "Appuyez sur {btn:searchWithSettings}. Les appareils apparaissent dans la liste au fur et à mesure qu'ils répondent. Leurs listes d'objets sont lues à l'ouverture d'un appareil, ou pour tous les appareils avec {btn:lists.read} ; jusque-là, la colonne indique « non lue ».",
      "Choisissez un appareil : ses informations s'affichent à côté de la liste. {btn:dev.openPoints} lit ses points de données.",
    ],
    causes: [
      "Aucun appareil trouvé : vérifiez l'adaptateur réseau. Un portable avec Wi-Fi et câble en a deux. Si le sous-réseau ou le BBMD de l’installation est joignable par un autre, BACnetIO le signale, avec le bouton {btn:route.switch}.",
      "Un pare-feu sur cet appareil peut bloquer BACnet (port UDP 47808). Autorisez BACnetIO quand le système le demande au premier démarrage.",
      "L'installation utilise un autre port : saisissez-le sous {btn:port}.",
      "L'installation se trouve dans un autre sous-réseau : voir {guide:vpn}.",
      "Un seul appareil manque : {btn:locate.short} l'ouvre par son adresse.",
    ],
  },
  filters: {
    title: "Trouver un appareil dans une longue liste",
    intro: "La liste des appareils peut être réduite à ce que vous cherchez. Les filtres ne font que masquer des lignes ; ils n'envoient rien à l'installation.",
    steps: [
      "Saisissez un mot dans {btn:filter.devices} : il trouve le nom, le fabricant, le modèle, l'ID d'appareil et l'adresse.",
      "Appuyez sur {btn:dfilter.button} et cochez ce que vous voulez : réseau ou routeur, fabricant ou modèle, adresse IP ou plage, plage d'ID d'appareil, état (répond ou non, objets lus ou non, avec alarme ou défaut) et dernière recherche. Chaque filtre figure comme puce au-dessus de la liste ; la puce le retire. Une ligne indique combien d'appareils sont affichés.",
      "Après une recherche limitée à des réseaux, une adresse ou une plage d'ID, la liste montre {btn:dfilter.onlyLast} ; {btn:dfilter.all} montre tout le site. Les nouveaux appareils de cette recherche sont marqués.",
      "Les exports et {btn:lists.read} ne prennent que les appareils affichés : dans le menu de {btn:export}, la case {btn:dfilter.exportShown} est cochée ; décochée, elle exporte tout. {btn:lists.read} propose d'abord {btn:lists.shown}.",
      "{btn:dfilter.reset} efface les filtres et le texte de recherche.",
    ],
    causes: [
      "Un appareil manque : un filtre, le texte de recherche ou le commutateur sur la dernière recherche le masque. {btn:dfilter.reset} montre de nouveau tout.",
      "Les coches d'un même filtre valent « ou » ; des filtres différents et le champ de recherche valent « et ».",
      "{btn:dfilter.alarm} ne peut pas correspondre aux appareils dont les points ne sont pas encore lus ; le panneau indique combien il y en a.",
      "Le filtre d'adresse IP ne s'applique pas aux appareils sur MS/TP ou BACnet/SC.",
      "Une page rechargée ou un autre site commence sans filtre.",
    ],
  },
  vpn: {
    title: "Atteindre une installation derrière un VPN",
    intro: "Un VPN ne transmet pas les broadcasts, donc un Who-Is n'atteint pas l'installation. BACnetIO interroge alors directement chaque adresse du sous-réseau de l'installation, ou s'inscrit auprès du BBMD de l'installation.",
    steps: [
      "Connectez le VPN.",
      "Ouvrez {btn:side.searchSettings} et choisissez l'adaptateur du VPN comme {btn:adapter.title}. Si l’adaptateur choisi n’est pas celui par lequel l’installation est joignable, une ligne le signale ; {btn:route.switch} choisit le bon.",
      "Saisissez le sous-réseau de l'installation sous {btn:subnet}, par exemple 192.168.10.0/24. Si l'installation a un BBMD, saisissez plutôt son adresse sous {btn:bbmd}.",
      "Appuyez sur {btn:searchWithSettings}.",
    ],
    causes: [
      "Rien trouvé : le VPN ne laisse peut-être passer que certains ports. BACnet a besoin d'UDP 47808, ou du port de l'installation sous {btn:port}.",
      "Le sous-réseau à saisir est celui de l'installation, pas celui du VPN. Le responsable du réseau de l'installation le connaît.",
      "Un grand sous-réseau prend du temps : n'interrogez que la partie où se trouvent les automates, par exemple un /24.",
      "Un seul appareil dont vous connaissez l'adresse : {btn:locate.short} l'ouvre directement.",
    ],
  },
  write: {
    title: "Écrire et libérer une valeur",
    intro: "Une valeur écrite agit immédiatement dans l'installation en service. BACnetIO liste chaque valeur que vous maintenez sous {btn:tab.log}, même après un redémarrage, pour que vous puissiez la libérer avant de partir.",
    steps: [
      "Ouvrez l'appareil et choisissez le point de données.",
      "Dans ses détails, appuyez sur {btn:changeValue}, puis sur {btn:unlock.allow}. BACnetIO le demande une fois par session.",
      "Saisissez la valeur et choisissez la {btn:priority} ; 8 (opérateur manuel) est la plus courante. Appuyez sur {btn:writeValue}.",
      "Quand vous avez terminé, libérez la valeur avec le bouton de libération de votre priorité dans les détails, ou avec {btn:release} sous {btn:tab.log}.",
      "Avant de quitter le site, {btn:leave} dans le menu du champ du site, dans le volet de navigation, à côté de {btn:side.allSites}, propose de libérer tout ce que vous maintenez encore.",
    ],
    causes: [
      "BACnetIO demande avant d'écrire : une priorité plus haute maintient une autre valeur, la vôtre n'agirait donc pas. Les priorités dans les détails montrent qui maintient quoi.",
      "Erreur de l'appareil : BACnetIO affiche sa raison, par exemple pas d'accès en écriture ou un mauvais mot de passe, et la garde dans le journal.",
      "La valeur revient : un autre système, comme la gestion technique du bâtiment, la réécrit à la même priorité ou à une plus haute.",
      "Le point est forcé : un commutateur manuel sur site agit, et les priorités n'agissent à nouveau qu'une fois qu'il est relâché.",
    ],
  },
  points: {
    title: "Lire les points d'un appareil",
    intro: "Les points de données d'un appareil sont dans une liste, groupés par partie d'installation quand les noms sont des chemins, sinon par type. Le point choisi s'affiche à côté avec sa valeur en direct, qui le maintient et toutes ses propriétés.",
    steps: [
      "Choisissez l'appareil dans la liste et appuyez sur {btn:dev.openPoints}. BACnetIO lit ses points et indique l'avancement.",
      "Trouvez des points avec {btn:filter}, ou n'en affichez qu'une partie avec les vues, comme {btn:view.faults} ou {btn:view.overridden}, ou avec {btn:filter.types}.{keys: Ctrl+F va à la recherche.}",
      "Choisissez un point : sa valeur suit en direct, ses priorités montrent qui le maintient, et toutes les propriétés de l'objet sont sous {btn:act.technical}.",
      "{btn:readAgain}, {btn:live.off}, {btn:compare.menu}, {btn:export} et {btn:dev.details} sont dans la barre de titre. {btn:view.label} au-dessus de la liste contient le regroupement, {btn:groups.open}, {btn:groups.close}, {btn:many.select} et {btn:winners.read}.",
    ],
    causes: [
      "La lecture est longue : un appareil sans ReadPropertyMultiple, ou sur MS/TP, est interrogé une valeur à la fois.",
      "Un point affiche une erreur : l'appareil a répondu par une erreur pour cette propriété. Les détails indiquent sa raison.",
      "Les groupes ne correspondent pas à l'installation : {btn:grouping.open} groupe les points du site selon un modèle à vous.",
    ],
  },
  bbmd: {
    title: "Un BBMD dans un autre sous-réseau",
    intro: "Un BBMD transmet les broadcasts entre sous-réseaux. BACnetIO s'y inscrit comme appareil étranger (foreign device), et le BBMD transmet le Who-Is à l'installation.",
    steps: [
      "Ouvrez {btn:side.searchSettings}.",
      "Saisissez l'adresse du BBMD sous {btn:bbmd}, par exemple 10.20.0.10, avec :port s'il n'utilise pas 47808.",
      "Appuyez sur {btn:searchWithSettings}.",
      "Pour voir comment les BBMD sont configurés, ouvrez les {btn:dev.details} d'un BBMD (clic sur lui dans le volet de navigation, ou {btn:dev.details} dans la barre de titre) et appuyez sur {btn:bbmd.read}. BACnetIO lit seulement ses tables et ne les modifie jamais.",
    ],
    causes: [
      "Le BBMD a refusé l'inscription : il n'accepte peut-être pas d'appareils étrangers, ou sa table est pleine.",
      "Le BBMD ne répond pas : vérifiez son adresse et son port, et qu'un pare-feu laisse passer l'UDP.",
      "Seule une partie de l'installation répond : les BBMD des autres sous-réseaux manquent dans les tables les uns des autres. {btn:bbmd.read} les montre.",
    ],
  },
  mstp: {
    title: "MS/TP par un adaptateur USB RS-485",
    intro: "Avec un adaptateur USB RS-485, BACnetIO travaille directement sur un bus MS/TP (Windows et Linux). Il écoute d'abord sans rien envoyer, puis entre dans l'anneau à jeton.",
    steps: [
      "Raccordez l'adaptateur au bus (A sur A, B sur B) et branchez-le sur cet ordinateur.",
      "Ouvrez {btn:side.searchSettings} et choisissez {btn:link.mstp} sous {btn:link.title}. Choisissez l'adaptateur sous {btn:mstp.port}.",
      "Laissez {btn:mstp.speed} sur {btn:mstp.findSpeed} et appuyez sur {btn:mstp.listen}. BACnetIO trouve la vitesse, les stations et une adresse libre pour lui-même.",
      "Appuyez sur {btn:mstp.join}. Les appareils du bus sont lus, écrits et enregistrés comme sur IP.",
      "Quand vous avez terminé, appuyez sur {btn:mstp.leave} dans le volet de navigation : cela libère le port.",
    ],
    causes: [
      "Aucun port trouvé : branchez l'adaptateur et appuyez sur {btn:mstp.lookAgain}. Sous Linux, votre utilisateur doit être une fois ajouté au groupe dialout.",
      "Rien entendu : vérifiez le câblage (A et B), la terminaison et que l'adaptateur est bien sur le bus.",
      "Seulement des trames endommagées : A et B sont peut-être inversés, la terminaison manque, ou le bus tourne à une vitesse que BACnetIO n'essaie pas.",
      "Aucun maître ne prend BACnetIO dans l'anneau à jeton : Max_Master est peut-être réglé trop bas (1 à 127, au moins la propre station de BACnetIO), si bien que les maîtres n'interrogent jamais son adresse. Écoutez à nouveau et entrez avec l'adresse et le Max_Master proposés.",
    ],
  },
  sc: {
    title: "Ouvrir une installation BACnet/SC",
    intro: "En BACnet/SC, les appareils communiquent par un hub, sur des connexions chiffrées par TLS. BACnetIO a besoin de trois fichiers de l'intégrateur : la CA du site, un certificat pour BACnetIO et sa clé privée, souvent tous dans un fichier PKCS#12.",
    steps: [
      "Ouvrez {btn:side.searchSettings} et choisissez {btn:link.sc} sous {btn:link.title}. Saisissez l'adresse du hub sous {btn:sc.hub}.",
      "Pour {btn:sc.line.ca}, {btn:sc.line.own} et {btn:sc.line.key}, appuyez sur {btn:sc.choose} et choisissez le fichier. Un fichier PKCS#12 remplit les trois lignes d'un coup.",
      "Si un fichier a un mot de passe, saisissez-le et appuyez sur {btn:sc.open}. Chaque ligne dit ce que BACnetIO a trouvé : valable jusqu'au, expiré, pas de cette CA, ne correspond pas.",
      "Appuyez sur {btn:sc.connect}. Les appareils du réseau SC sont lus, écrits et enregistrés comme sur IP.",
      "Quand vous avez terminé, appuyez sur {btn:sc.leave} dans le volet de navigation.",
    ],
    causes: [
      "Aucun hub ne répond : vérifiez l'adresse et que cet appareil atteint le hub (VPN, pare-feu, port).",
      "Le certificat du hub ne vient pas de la CA du site : le fichier CA n'est pas le bon, ou l'adresse n'est pas le hub de ce site.",
      "Le hub refuse le certificat de BACnetIO : il vient d'une autre CA, a expiré, ou le hub ne l'admet pas encore. Demandez à l'intégrateur.",
      "La clé ne correspond pas : le fichier de clé appartient à un autre certificat.",
    ],
  },
  watch: {
    title: "Garder un œil sur des valeurs",
    intro: "La liste de suivi montre ensemble des points de plusieurs appareils, avec leurs valeurs en direct.",
    steps: [
      "Choisissez un point dans {btn:tab.devices} et appuyez sur {btn:act.watch}, ou choisissez-en plusieurs {pick} et appuyez sur {btn:many.watchAll}.",
      "Ouvrez {btn:tab.watch} dans le volet de navigation : les valeurs suivent en direct.",
      "Choisissez une ligne pour ouvrir le point dans son appareil.",
    ],
    causes: [
      "Une valeur reste ancienne : l'appareil ne signale pas les changements (COV) et il est interrogé à intervalles.",
    ],
  },
  record: {
    title: "Enregistrer des valeurs",
    intro: "Un enregistrement mesure les valeurs choisies à intervalle régulier ou à chaque changement, en graphiques et en CSV ou Excel. Il est sauvegardé chaque minute. Après un redémarrage, ses valeurs sont de nouveau proposées sur la page de l’enregistrement, à enregistrer en CSV ou à écarter ; l’enregistrement ne redémarre pas de lui-même.",
    steps: [
      "Choisissez un point et appuyez sur {btn:act.record} dans ses détails, ou choisissez-en plusieurs {pick} et appuyez sur {btn:many.recordAll}.",
      "Ouvrez {btn:tab.recording}, choisissez l'intervalle sous {btn:rec.interval} et appuyez sur {btn:rec.start}.",
      "Regardez les graphiques, un par un ou ensemble, et zoomez sur une période.",
      "Enregistrez les valeurs avec {btn:rec.export} ou {btn:xlsx.recExport}.",
    ],
    causes: [
      "Rien n'est mesuré : l'enregistrement ne tourne qu'après {btn:rec.start}.",
      "Un point est interrogé au lieu d'être signalé à chaque changement : l'appareil ne le signale pas de lui-même (COV refusé).",
      "Des trous dans le graphique : l'appareil n'a pas répondu à ce moment-là.",
    ],
  },
  reference: {
    title: "Voir ce qui a changé, comparer deux appareils",
    intro: "Une référence mémorise toutes les valeurs d'un appareil, pour voir plus tard ce qui a changé, par exemple avant et après la mise en service. Une comparaison montre deux appareils côte à côte.",
    steps: [
      "Ouvrez l'appareil et appuyez sur {btn:ref.save} sous {btn:compare.menu}.",
      "Plus tard, la vue {btn:view.changed} montre chaque point dont la valeur a changé depuis, avec la valeur qu'il avait.",
      "Pour comparer avec un autre appareil, appuyez sur {btn:compare.open} sous {btn:compare.menu} et choisissez-le. Les points sont associés par leur nom.",
    ],
    causes: [
      "Tout compte comme changé : la référence appartient à un autre état de l'installation. Enregistrez-en une nouvelle.",
      "Une comparaison montre surtout « absent » : les deux appareils nomment leurs points différemment.",
    ],
  },
  exports: {
    title: "Excel, CSV, impression, EDE",
    intro: "Chaque liste quitte BACnetIO sous forme de fichier : CSV et Excel, une page à imprimer ou à enregistrer en PDF, et des fichiers EDE pour les systèmes de gestion.",
    steps: [
      "La liste des appareils et tout le site : {btn:export} dans la barre de titre de la liste des appareils, avec {btn:export.devices}, {btn:xlsx.devicesExport}, {btn:xlsx.site} et {btn:ede.site}. Les appareils pas encore lus sont lus d'abord ; avec des filtres, seulement les appareils affichés, voir {guide:filters}.",
      "Les points d'un appareil : {btn:export} dans la barre de titre de sa liste de points, avec Excel et CSV (aussi avec les priorités), EDE et ses textes d'état.",
      "Pour imprimer : {btn:print.open} sous {btn:export}, avec le filtre de la liste. La boîte de dialogue d'impression propose aussi Enregistrer en PDF.",
      "Les valeurs maintenues et l'enregistrement ont leur propre {btn:export} dans la barre de titre, avec CSV et Excel.",
    ],
    causes: [
      "Le fichier EDE ne contient pas tous les appareils : ceux qui n'ont pas pu être lus sont laissés de côté, et BACnetIO dit combien.",
      "Les fichiers du site portent le nom du site : donnez-lui d'abord un nom sous {btn:side.allSites}.",
    ],
  },
  capture: {
    title: "Capture pour Wireshark",
    intro: "BACnetIO enregistre son propre trafic BACnet dans un fichier que Wireshark ouvre, sans rien installer et sans droits d'administrateur. Sur MS/TP, toutes les trames du bus y figurent.",
    steps: [
      "Ouvrez {btn:tab.settings} et, dans {btn:capture.title}, appuyez sur {btn:capture.start}.",
      "Faites ce que vous voulez observer, par exemple lire un appareil.",
      "Appuyez sur {btn:capture.stop}, puis sur {btn:capture.save}, et ouvrez le fichier dans Wireshark.",
    ],
    causes: [
      "Le trafic d'autres programmes manque : la capture ne contient que ce que BACnetIO envoie et reçoit.",
      "La capture était pleine : au plus 100 000 paquets sont gardés, les plus anciens sont laissés de côté.",
    ],
  },
  sites: {
    title: "Garder et rouvrir des sites",
    intro: "Chaque recherche garde son site : les appareils, ce qui a été lu et le regroupement. Vous le rouvrez plus tard, même sans l'installation, ou le transmettez sous forme de fichier.",
    steps: [
      "Ouvrez {btn:side.allSites} sous le nom du site dans le volet de navigation.",
      "{btn:sites.rename} donne à un site votre propre nom ; sans nom, il porte celui du réseau.",
      "{btn:sites.open} affiche à nouveau un site ; {btn:sites.file} l'enregistre, {btn:sites.import} en lit un.",
    ],
    causes: [
      "Les valeurs sont anciennes : un site rouvert montre ce qui a été lu alors. Relancez une recherche pour lire l'installation maintenant.",
    ],
  },
  ai: {
    title: "Laisser un programme d'IA lire l'installation",
    intro: "Un programme d'IA sur cet ordinateur (Claude Desktop, Claude Code et d'autres) peut lire ce que BACnetIO lit. Il n'écrit jamais de lui-même dans l'installation. Ce qu'il lit va chez le fournisseur de l'IA.",
    steps: [
      "Ouvrez {btn:tab.settings} et, dans {btn:ai.title}, appuyez sur {btn:ai.allow}.",
      "Connectez le programme d'IA avec la commande ou l'adresse affichée ; {btn:ai.copy} la copie.",
      "Posez des questions à l'IA sur l'installation. {btn:ai.did} liste ce qu'elle a lu ; la barre d'état l'indique pendant la lecture.",
      "Pour que l'IA puisse proposer l'écriture ou la libération d'un point, appuyez aussi sur {btn:ai.proposeAllow}. Une proposition attend dans la barre d'état : cliquez dessus, lisez la raison de l'IA, appuyez sur {btn:unlock.allow}, puis sur {btn:ai.pr.write} ou {btn:ai.pr.decline}. Rien n'est écrit avant.",
      "Appuyez sur {btn:ai.switchOff} quand c'est fini.",
    ],
    causes: [
      "L'IA dit qu'elle ne peut pas proposer d'écritures : appuyez sur {btn:ai.proposeAllow} sous {btn:ai.title}. Une proposition non décidée en 10 minutes expire.",
      "L'IA dit que l'accès IA est désactivé : il l'est tant que vous n'avez pas appuyé sur {btn:ai.allow}, et après chaque nouvelle installation.",
      "L'IA ne trouve aucun appareil : cherchez d'abord l'installation dans BACnetIO ; une fois une connexion ouverte, l'IA peut chercher aussi.",
    ],
  },
  plugins: {
    title: "Extensions",
    intro: "Une extension ajoute un contrôle, un rapport ou une vue, un fichier chacune (….bacnetio-plugin ou ….bacnetio-plugin.html). Elle lit ce que BACnetIO lit, mais ne peut jamais écrire dans l'installation.",
    steps: [
      "Ouvrez {btn:tab.settings} et, dans {btn:plugins.title}, appuyez sur {btn:plugins.install}. Choisissez le fichier.",
      "L'extension obtient une page dans le volet de navigation et peut marquer des appareils et des points dans les listes.",
      "Désactivez-la ou supprimez-la au même endroit.",
    ],
    causes: [
      "N'installez que des extensions de confiance : elles voient tout ce que BACnetIO lit.",
    ],
  },
  keys: {
    title: "Touches",
    intro: "Les touches agissent partout, sauf dans un champ de saisie.",
  },
};
