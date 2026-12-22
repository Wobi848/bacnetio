// Die Anleitungen der Hilfe auf Deutsch (docs/concept-help.md). Same guides and steps as en.js.

export default {
  find: {
    title: "Geräte finden",
    intro: "BACnetIO sendet ein Who-Is und fragt zusätzlich die Adressen des Netzes einzeln ab. So werden auch Geräte gefunden, die auf ein Who-Is nicht antworten.",
    steps: [
      "Dieses Gerät mit dem Netz der Anlage verbinden.",
      "Im Navigationsbereich {btn:side.searchSettings} öffnen und den {btn:adapter.title} wählen, der zur Anlage führt.",
      "{btn:searchWithSettings} drücken. Die Geräte erscheinen in der Liste, sobald sie antworten. Ihre Objektlisten werden gelesen, wenn ein Gerät geöffnet wird, oder für alle Geräte mit {btn:lists.read}; bis dahin steht in der Spalte „nicht gelesen“.",
      "Ein Gerät wählen: Seine Angaben stehen neben der Liste. {btn:dev.openPoints} liest seine Datenpunkte.",
    ],
    causes: [
      "Kein Gerät gefunden: den Netzwerkadapter prüfen. Ein Laptop mit WLAN und Kabel hat zwei. Wird das Subnetz oder der BBMD der Anlage über einen anderen erreicht, sagt BACnetIO das, mit dem Knopf {btn:route.switch}.",
      "Eine Firewall auf diesem Gerät kann BACnet sperren (UDP-Port 47808). BACnetIO zulassen, wenn das System beim ersten Start danach fragt.",
      "Die Anlage nutzt einen anderen Port: ihn unter {btn:port} eintragen.",
      "Die Anlage liegt in einem anderen Subnetz: siehe {guide:vpn}.",
      "Ein einzelnes Gerät fehlt: {btn:locate.short} öffnet es über seine Adresse.",
    ],
  },
  filters: {
    title: "Ein Gerät in einer langen Liste finden",
    intro: "Die Geräteliste lässt sich auf das einengen, was Sie suchen. Filter blenden nur Zeilen aus; sie senden nichts an die Anlage.",
    steps: [
      "Ein Wort in {btn:filter.devices} eingeben: Es findet Name, Hersteller, Modell, Geräte-ID und Adresse.",
      "{btn:dfilter.button} drücken und ankreuzen, was gewünscht ist: Netz oder Router, Hersteller oder Modell, IP-Adresse oder -Bereich, Bereich der Geräte-ID, Zustand (antwortet oder nicht, Objekte gelesen oder nicht, mit Alarm oder Störung) und letzte Suche. Jeder Filter steht als Chip über der Liste; der Chip entfernt ihn. Eine Zeile nennt, wie viele Geräte angezeigt werden.",
      "Nach einer Suche, die auf Netze, eine Adresse oder einen ID-Bereich eingeschränkt war, zeigt die Liste {btn:dfilter.onlyLast}; {btn:dfilter.all} zeigt die ganze Anlage. Die neuen Geräte dieser Suche sind markiert.",
      "Exporte und {btn:lists.read} übernehmen nur die angezeigten Geräte: Im Menü von {btn:export} ist das Häkchen {btn:dfilter.exportShown} gesetzt; ohne Häkchen wird alles exportiert. {btn:lists.read} bietet zuerst {btn:lists.shown} an.",
      "{btn:dfilter.reset} löscht die Filter und den Suchtext.",
    ],
    causes: [
      "Ein Gerät fehlt: Ein Filter, der Suchtext oder der Schalter auf die letzte Suche blendet es aus. {btn:dfilter.reset} zeigt wieder alles.",
      "Häkchen innerhalb eines Filters gelten als «oder»; verschiedene Filter und das Suchfeld als «und».",
      "{btn:dfilter.alarm} kann auf Geräte, deren Punkte noch nicht gelesen sind, nicht zutreffen; das Fenster nennt, wie viele es sind.",
      "Der Filter für die IP-Adresse gilt nicht für Geräte an MS/TP oder BACnet/SC.",
      "Eine neu geladene Seite oder eine andere Anlage beginnt ohne Filter.",
    ],
  },
  vpn: {
    title: "Anlage hinter einem VPN erreichen",
    intro: "Ein VPN leitet keine Broadcasts weiter, ein Who-Is erreicht die Anlage also nicht. BACnetIO fragt dann jede Adresse im Subnetz der Anlage direkt ab oder meldet sich beim BBMD der Anlage an.",
    steps: [
      "Das VPN verbinden.",
      "{btn:side.searchSettings} öffnen und als {btn:adapter.title} den Adapter des VPN wählen. Ist ein anderer Adapter gewählt als der, über den die Anlage erreichbar ist, steht das in einer Zeile; {btn:route.switch} wählt den richtigen.",
      "Unter {btn:subnet} das Subnetz der Anlage eintragen, zum Beispiel 192.168.10.0/24. Hat die Anlage einen BBMD, stattdessen seine Adresse unter {btn:bbmd} eintragen.",
      "{btn:searchWithSettings} drücken.",
    ],
    causes: [
      "Nichts gefunden: Das VPN lässt vielleicht nur einzelne Ports durch. BACnet braucht UDP 47808 oder den Port der Anlage unter {btn:port}.",
      "Einzutragen ist das Subnetz der Anlage, nicht das des VPN. Wer das Netz der Anlage betreut, kennt es.",
      "Ein grosses Subnetz dauert lange: nur den Teil abfragen, in dem die Regler stehen, zum Beispiel ein /24.",
      "Ein einzelnes Gerät mit bekannter Adresse: {btn:locate.short} öffnet es direkt.",
    ],
  },
  write: {
    title: "Wert schreiben und freigeben",
    intro: "Ein geschriebener Wert wirkt sofort in der laufenden Anlage. BACnetIO führt jeden Wert, den du hältst, unter {btn:tab.log}, auch nach einem Neustart. So kannst du ihn freigeben, bevor du gehst.",
    steps: [
      "Das Gerät öffnen und den Datenpunkt wählen.",
      "In seinen Details {btn:changeValue} drücken, dann {btn:unlock.allow}. BACnetIO fragt das einmal pro Sitzung.",
      "Den Wert eingeben und die {btn:priority} wählen; üblich ist 8 (manueller Bediener). {btn:writeValue} drücken.",
      "Wenn du fertig bist, den Wert freigeben: mit dem Freigabe-Button deiner Priorität in den Details oder mit {btn:release} unter {btn:tab.log}.",
      "Bevor du die Anlage verlässt, bietet {btn:leave} im Menü des Anlagenfelds im Navigationsbereich, neben {btn:side.allSites}, an, alles freizugeben, was du noch hältst.",
    ],
    causes: [
      "BACnetIO fragt vor dem Schreiben nach: Eine höhere Priorität hält einen anderen Wert, deiner würde nicht wirken. Die Prioritäten in den Details zeigen, wer was hält.",
      "Fehler vom Gerät: BACnetIO zeigt seinen Grund, zum Beispiel kein Schreibrecht oder ein falsches Passwort, und hält ihn im Protokoll fest.",
      "Der Wert springt zurück: Ein anderes System, etwa das Leitsystem, schreibt ihn mit gleicher oder höherer Priorität wieder.",
      "Der Punkt ist übersteuert: Vor Ort wirkt ein Handschalter. Die Prioritäten wirken erst wieder, wenn er zurückgestellt ist.",
    ],
  },
  points: {
    title: "Datenpunkte eines Geräts lesen",
    intro: "Die Datenpunkte eines Geräts stehen in einer Liste, nach Anlageteil gruppiert, wo die Namen Pfade sind, sonst nach Art. Der gewählte Punkt steht daneben, mit seinem Wert live, wer ihn hält und allen Eigenschaften.",
    steps: [
      "Das Gerät in der Liste wählen und {btn:dev.openPoints} drücken. BACnetIO liest seine Punkte und zeigt, wie weit es ist.",
      "Punkte mit {btn:filter} finden oder mit den Ansichten nur einige zeigen, etwa {btn:view.faults} oder {btn:view.overridden}, oder mit {btn:filter.types}.{keys: Strg+F springt in die Suche.}",
      "Einen Punkt wählen: Sein Wert folgt live, seine Prioritäten zeigen, wer ihn hält, und unter {btn:act.technical} stehen alle Eigenschaften des Objekts.",
      "{btn:readAgain}, {btn:live.off}, {btn:compare.menu}, {btn:export} und {btn:dev.details} stehen in der Titelleiste. {btn:view.label} über der Liste enthält die Gruppierung, {btn:groups.open}, {btn:groups.close}, {btn:many.select} und {btn:winners.read}.",
    ],
    causes: [
      "Das Lesen dauert lange: Ein Gerät ohne ReadPropertyMultiple oder eines am MS/TP wird Wert für Wert gefragt.",
      "Ein Punkt zeigt einen Fehler: Das Gerät hat für diese Eigenschaft einen Fehler geantwortet. Die Details nennen seinen Grund.",
      "Die Gruppen passen nicht zur Anlage: {btn:grouping.open} gruppiert die Punkte der Anlage nach einem eigenen Muster.",
    ],
  },
  bbmd: {
    title: "BBMD in einem anderen Subnetz",
    intro: "Ein BBMD gibt Broadcasts zwischen Subnetzen weiter. BACnetIO meldet sich bei ihm als Fremdgerät (Foreign Device) an, und der BBMD gibt das Who-Is an die Anlage weiter.",
    steps: [
      "{btn:side.searchSettings} öffnen.",
      "Die Adresse des BBMD unter {btn:bbmd} eintragen, zum Beispiel 10.20.0.10, mit :Port, wenn er nicht 47808 nutzt.",
      "{btn:searchWithSettings} drücken.",
      "Um zu sehen, wie die BBMDs eingerichtet sind, die {btn:dev.details} eines BBMD öffnen (Klick darauf im Navigationsbereich oder {btn:dev.details} in der Titelleiste) und {btn:bbmd.read} drücken. BACnetIO liest seine Tabellen nur und ändert sie nie.",
    ],
    causes: [
      "Der BBMD hat die Anmeldung abgelehnt: Vielleicht nimmt er keine Fremdgeräte an, oder seine Tabelle dafür ist voll.",
      "Der BBMD antwortet nicht: seine Adresse und den Port prüfen, und ob eine Firewall UDP durchlässt.",
      "Nur ein Teil der Anlage antwortet: Den BBMDs der anderen Subnetze fehlen die Einträge der anderen. {btn:bbmd.read} zeigt sie.",
    ],
  },
  mstp: {
    title: "MS/TP über einen USB-RS-485-Adapter",
    intro: "Mit einem USB-RS-485-Adapter arbeitet BACnetIO direkt an einem MS/TP-Strang (Windows und Linux). Es hört zuerst mit, ohne etwas zu senden, und nimmt dann am Token-Ring teil.",
    steps: [
      "Den Adapter an den Strang anschliessen (A an A, B an B) und in diesen Computer stecken.",
      "{btn:side.searchSettings} öffnen und unter {btn:link.title} {btn:link.mstp} wählen. Unter {btn:mstp.port} den Adapter wählen.",
      "{btn:mstp.speed} auf {btn:mstp.findSpeed} lassen und {btn:mstp.listen} drücken. BACnetIO findet die Geschwindigkeit, die Stationen und eine freie Adresse für sich.",
      "{btn:mstp.join} drücken. Die Geräte am Strang werden gelesen, geschrieben und aufgezeichnet wie über IP.",
      "Wenn du fertig bist, im Navigationsbereich {btn:mstp.leave} drücken: Das gibt den Anschluss frei.",
    ],
    causes: [
      "Kein Anschluss gefunden: den Adapter einstecken und {btn:mstp.lookAgain} drücken. Unter Linux muss dein Benutzer einmal in die Gruppe dialout.",
      "Nichts gehört: die Verdrahtung (A und B), den Abschluss und den Sitz des Adapters am Strang prüfen.",
      "Nur beschädigte Telegramme: A und B vielleicht vertauscht, der Abschluss fehlt, oder der Strang läuft mit einer Geschwindigkeit, die BACnetIO nicht probiert.",
      "Kein Master nimmt BACnetIO in den Token-Ring auf: Max_Master ist vielleicht zu tief eingestellt (1 bis 127, mindestens die eigene Station von BACnetIO), sodass die Master dessen Adresse nie abfragen. Neu mithören und mit der angebotenen Adresse und dem angebotenen Max_Master teilnehmen.",
    ],
  },
  sc: {
    title: "Eine BACnet/SC-Anlage öffnen",
    intro: "Bei BACnet/SC sprechen die Geräte über einen Hub mit TLS-verschlüsselten Verbindungen. BACnetIO braucht vom Integrator drei Dateien: die CA der Anlage, ein Zertifikat für BACnetIO und seinen privaten Schlüssel, oft alles in einer PKCS#12-Datei.",
    steps: [
      "{btn:side.searchSettings} öffnen und unter {btn:link.title} {btn:link.sc} wählen. Unter {btn:sc.hub} die Adresse des Hubs eingeben.",
      "Bei {btn:sc.line.ca}, {btn:sc.line.own} und {btn:sc.line.key} jeweils {btn:sc.choose} drücken und die Datei wählen. Eine PKCS#12-Datei füllt alle drei Zeilen auf einmal.",
      "Hat eine Datei ein Passwort, es eingeben und {btn:sc.open} drücken. Jede Zeile sagt, was BACnetIO gefunden hat: gültig bis, abgelaufen, nicht von dieser CA, passt nicht.",
      "{btn:sc.connect} drücken. Die Geräte im SC-Netz werden gelesen, geschrieben und aufgezeichnet wie über IP.",
      "Wenn du fertig bist, im Navigationsbereich {btn:sc.leave} drücken.",
    ],
    causes: [
      "Kein Hub antwortet: die Adresse prüfen, und ob dieses Gerät den Hub erreicht (VPN, Firewall, Port).",
      "Das Zertifikat des Hubs ist nicht von der CA der Anlage: falsche CA-Datei, oder die Adresse ist nicht der Hub dieser Anlage.",
      "Der Hub lehnt das Zertifikat von BACnetIO ab: Es ist von einer anderen CA, abgelaufen, oder der Hub lässt es noch nicht zu. Beim Integrator nachfragen.",
      "Der Schlüssel passt nicht: Die Schlüsseldatei gehört zu einem anderen Zertifikat.",
    ],
  },
  watch: {
    title: "Werte im Blick behalten",
    intro: "Die Merkliste zeigt Punkte mehrerer Geräte zusammen, mit ihren Werten live.",
    steps: [
      "In {btn:tab.devices} einen Punkt wählen und {btn:act.watch} drücken, oder mehrere {pick} wählen und {btn:many.watchAll} drücken.",
      "Im Navigationsbereich {btn:tab.watch} öffnen: Die Werte folgen live.",
      "Eine Zeile wählen, um den Punkt in seinem Gerät zu öffnen.",
    ],
    causes: [
      "Ein Wert bleibt alt: Das Gerät meldet Änderungen nicht selbst (COV) und wird in Abständen neu gefragt.",
    ],
  },
  record: {
    title: "Werte aufzeichnen",
    intro: "Eine Aufzeichnung misst gewählte Werte in einem Intervall oder bei jeder Änderung, als Kurven und als CSV oder Excel. Sie wird jede Minute gesichert. Nach einem Neustart werden ihre Werte auf der Seite der Aufzeichnung wieder angeboten, zum Speichern als CSV oder zum Verwerfen; die Aufzeichnung startet nicht von selbst wieder.",
    steps: [
      "Einen Punkt wählen und in seinen Details {btn:act.record} drücken, oder mehrere {pick} wählen und {btn:many.recordAll} drücken.",
      "{btn:tab.recording} öffnen, unter {btn:rec.interval} das Intervall wählen und {btn:rec.start} drücken.",
      "Die Kurven einzeln oder zusammen ansehen und in einen Zeitraum hineinzoomen.",
      "Die Werte mit {btn:rec.export} oder {btn:xlsx.recExport} speichern.",
    ],
    causes: [
      "Es wird nichts gemessen: Die Aufzeichnung läuft erst nach {btn:rec.start}.",
      "Ein Punkt wird abgefragt statt bei Änderung gemeldet: Das Gerät meldet ihn nicht selbst (COV abgelehnt).",
      "Lücken in der Kurve: Das Gerät hat zu dieser Zeit nicht geantwortet.",
    ],
  },
  reference: {
    title: "Änderungen sehen, zwei Geräte vergleichen",
    intro: "Eine Referenz merkt sich alle Werte eines Geräts, damit du später siehst, was sich geändert hat, etwa vor und nach der Inbetriebnahme. Ein Vergleich zeigt zwei Geräte nebeneinander.",
    steps: [
      "Das Gerät öffnen und unter {btn:compare.menu} {btn:ref.save} drücken.",
      "Später zeigt die Ansicht {btn:view.changed} jeden Punkt, dessen Wert sich seither geändert hat, mit dem Wert von damals.",
      "Für einen Vergleich mit einem anderen Gerät unter {btn:compare.menu} {btn:compare.open} drücken und das Gerät wählen. Die Punkte werden nach Namen zugeordnet.",
    ],
    causes: [
      "Alles gilt als geändert: Die Referenz gehört zu einem anderen Zustand der Anlage. Eine neue speichern.",
      "Ein Vergleich zeigt meist «nicht vorhanden»: Die beiden Geräte benennen ihre Punkte verschieden.",
    ],
  },
  exports: {
    title: "Excel, CSV, Drucken, EDE",
    intro: "Jede Liste verlässt BACnetIO als Datei: CSV und Excel, eine Seite zum Drucken oder als PDF, und EDE-Dateien für Leitsysteme.",
    steps: [
      "Die Geräteliste und die ganze Anlage: {btn:export} in der Titelleiste der Geräteliste, mit {btn:export.devices}, {btn:xlsx.devicesExport}, {btn:xlsx.site} und {btn:ede.site}. Noch nicht gelesene Geräte werden zuerst gelesen; bei gesetzten Filtern nur die angezeigten, siehe {guide:filters}.",
      "Die Punkte eines Geräts: {btn:export} in der Titelleiste seiner Punkteliste, mit Excel und CSV (auch mit Prioritäten), EDE und seinen Zustandstexten.",
      "Zum Drucken: {btn:print.open} unter {btn:export}, mit dem Filter der Liste. Der Druckdialog bietet auch «Als PDF speichern».",
      "Die gehaltenen Werte und die Aufzeichnung haben ein eigenes {btn:export} in der Titelleiste, mit CSV und Excel.",
    ],
    causes: [
      "In der EDE-Datei fehlen Geräte: Was nicht gelesen werden konnte, fehlt, und BACnetIO sagt, wie viele.",
      "Die Dateien der Anlage heissen nach der Anlage: ihr zuerst unter {btn:side.allSites} einen Namen geben.",
    ],
  },
  capture: {
    title: "Mitschnitt für Wireshark",
    intro: "BACnetIO schneidet seinen eigenen BACnet-Verkehr als Datei mit, die Wireshark öffnet, ohne Installation und ohne Administratorrechte. Am MS/TP ist jedes Telegramm auf dem Strang darin.",
    steps: [
      "{btn:tab.settings} öffnen und in {btn:capture.title} {btn:capture.start} drücken.",
      "Tun, was du ansehen willst, zum Beispiel ein Gerät lesen.",
      "{btn:capture.stop} drücken, dann {btn:capture.save}, und die Datei in Wireshark öffnen.",
    ],
    causes: [
      "Verkehr anderer Programme fehlt: Der Mitschnitt enthält nur, was BACnetIO sendet und empfängt.",
      "Der Mitschnitt war voll: Höchstens 100 000 Pakete werden behalten, die ältesten fallen weg.",
    ],
  },
  sites: {
    title: "Anlagen behalten und öffnen",
    intro: "Jede Suche behält ihre Anlage: die Geräte, was gelesen wurde, und die Gruppierung. Du öffnest sie später wieder, auch ohne die Anlage, oder gibst sie als Datei weiter.",
    steps: [
      "{btn:side.allSites} unter dem Namen der Anlage im Navigationsbereich öffnen.",
      "{btn:sites.rename} gibt einer Anlage einen eigenen Namen; ohne heisst sie nach dem Netz.",
      "{btn:sites.open} zeigt eine Anlage wieder; {btn:sites.file} speichert sie, {btn:sites.import} liest eine ein.",
    ],
    causes: [
      "Die Werte sind alt: Eine geöffnete Anlage zeigt, was damals gelesen wurde. Neu suchen, um die Anlage jetzt zu lesen.",
    ],
  },
  ai: {
    title: "Ein KI-Programm die Anlage lesen lassen",
    intro: "Ein KI-Programm auf diesem Computer (Claude Desktop, Claude Code und andere) kann lesen, was BACnetIO liest. Es schreibt nie von sich aus in die Anlage. Was es liest, geht an den Anbieter der KI.",
    steps: [
      "{btn:tab.settings} öffnen und in {btn:ai.title} {btn:ai.allow} drücken.",
      "Das KI-Programm mit dem Befehl oder der Adresse verbinden, die dort stehen; {btn:ai.copy} kopiert sie.",
      "Die KI nach der Anlage fragen. {btn:ai.did} listet, was sie gelesen hat; die Statuszeile zeigt, während sie liest.",
      "Damit die KI das Schreiben oder Freigeben eines Punkts vorschlagen kann, zusätzlich {btn:ai.proposeAllow} drücken. Ein Vorschlag wartet in der Statusleiste: anklicken, die Begründung der KI lesen, {btn:unlock.allow} drücken, dann {btn:ai.pr.write} oder {btn:ai.pr.decline}. Vorher wird nichts geschrieben.",
      "Wenn sie fertig ist, {btn:ai.switchOff} drücken.",
    ],
    causes: [
      "Die KI meldet, sie dürfe nichts vorschlagen: unter {btn:ai.title} {btn:ai.proposeAllow} drücken. Ein Vorschlag, der nicht innerhalb von 10 Minuten entschieden wird, verfällt.",
      "Die KI meldet, der KI-Zugriff sei aus: Er ist aus, bis du {btn:ai.allow} drückst, auch nach jeder neuen Installation.",
      "Die KI findet keine Geräte: Zuerst die Anlage in BACnetIO suchen; sobald eine Verbindung offen ist, kann auch die KI suchen.",
    ],
  },
  plugins: {
    title: "Erweiterungen",
    intro: "Eine Erweiterung bringt eine Prüfung, einen Bericht oder eine Ansicht, je eine Datei (….bacnetio-plugin oder ….bacnetio-plugin.html). Sie liest, was BACnetIO liest, kann aber nie in die Anlage schreiben.",
    steps: [
      "{btn:tab.settings} öffnen und in {btn:plugins.title} {btn:plugins.install} drücken. Die Datei wählen.",
      "Die Erweiterung bekommt eine Seite im Navigationsbereich und kann Geräte und Punkte in den Listen markieren.",
      "Am selben Ort wird sie ausgeschaltet oder entfernt.",
    ],
    causes: [
      "Nur Erweiterungen installieren, denen du vertraust: Sie sehen alles, was BACnetIO liest.",
    ],
  },
  keys: {
    title: "Tasten",
    intro: "Die Tasten wirken überall ausser in einem Eingabefeld.",
  },
};
