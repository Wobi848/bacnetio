// The help's guides in English (docs/concept-help.md). {btn:key} names a button or field by the
// interface's own text, {guide:id} another guide by its title; the order and targets are in help.js.

export default {
  find: {
    title: "Find the devices",
    intro: "BACnetIO sends a Who-Is and also asks the addresses of the network one by one, so devices that do not answer a Who-Is are found too.",
    steps: [
      "Connect this device to the plant's network.",
      "Open {btn:side.searchSettings} in the navigation pane and choose the {btn:adapter.title} that leads to the plant.",
      "Press {btn:searchWithSettings}. The devices appear in the list as they answer. Their object lists are read when a device is opened, or for all devices with {btn:lists.read}; until then the column says “not read”.",
      "Choose a device: its facts stand beside the list. {btn:dev.openPoints} reads its data points.",
    ],
    causes: [
      "No device found: check the network adapter. A laptop with Wi-Fi and a cable has two. If the plant subnet or BBMD is reached over another one, BACnetIO says so with the button {btn:route.switch}.",
      "A firewall on this device can block BACnet (UDP port 47808). Allow BACnetIO when the system asks at the first start.",
      "The plant uses another port: enter it under {btn:port}.",
      "The plant lies in another subnet: see {guide:vpn}.",
      "A single device is missing: {btn:locate.short} opens it by its address.",
    ],
  },
  filters: {
    title: "Find a device in a long list",
    intro: "The device list can be narrowed to what you look for. Filters only hide rows; they never send anything to the plant.",
    steps: [
      "Type a word into {btn:filter.devices}: it finds name, vendor, model, device ID and address.",
      "Press {btn:dfilter.button} and tick what you want: network or router, vendor or model, IP address or range, device ID range, state (answers or not, objects read or not, with alarm or fault) and last search. Each filter stands as a chip above the list; the chip removes it. A line says how many devices are shown.",
      "After a search narrowed to networks, an address or an ID range, the list shows {btn:dfilter.onlyLast}; {btn:dfilter.all} shows the whole site. The new devices of that search are marked.",
      "Exports and {btn:lists.read} take only the shown devices: in the menu of {btn:export}, the tick {btn:dfilter.exportShown} is on; off, it exports everything. {btn:lists.read} offers {btn:lists.shown} first.",
      "{btn:dfilter.reset} clears the filters and the search text.",
    ],
    causes: [
      "A device is missing: a filter, the search text or the switch to the last search hides it. {btn:dfilter.reset} shows everything again.",
      "Ticks within one filter are “or”; different filters and the search field are “and”.",
      "{btn:dfilter.alarm} cannot match devices whose points are not read yet; the panel says how many there are.",
      "The IP address filter does not apply to MS/TP or BACnet/SC devices.",
      "A page loaded again or another site starts without filters.",
    ],
  },
  vpn: {
    title: "Reach a plant behind a VPN",
    intro: "A VPN does not pass on broadcasts, so a Who-Is does not reach the plant. BACnetIO then asks every address of the plant's subnet directly, or registers at the plant's BBMD.",
    steps: [
      "Connect the VPN.",
      "Open {btn:side.searchSettings} and choose the VPN's adapter as {btn:adapter.title}. If another adapter is chosen than the one the plant is reached over, a line says so; {btn:route.switch} chooses the right one.",
      "Enter the plant's subnet under {btn:subnet}, for example 192.168.10.0/24. If the plant has a BBMD, enter its address under {btn:bbmd} instead.",
      "Press {btn:searchWithSettings}.",
    ],
    causes: [
      "Nothing found: the VPN may pass only some ports. BACnet needs UDP 47808, or the port the plant uses under {btn:port}.",
      "The subnet to enter is the plant's, not the VPN's own. Whoever runs the plant's network knows it.",
      "A large subnet takes long: ask only the part where the controllers are, for example a /24.",
      "A single device known by its address: {btn:locate.short} opens it directly.",
    ],
  },
  write: {
    title: "Write and release a value",
    intro: "A value you write acts in the running plant at once. BACnetIO lists every value you hold under {btn:tab.log}, also after a restart, so you can release it before you leave.",
    steps: [
      "Open the device and choose the data point.",
      "In its details, press {btn:changeValue}, then {btn:unlock.allow}. BACnetIO asks this once per session.",
      "Enter the value and choose the {btn:priority}; 8 (manual operator) is the usual one. Press {btn:writeValue}.",
      "When you are done, release the value with the release button of your priority in the details, or with {btn:release} under {btn:tab.log}.",
      "Before you leave the site, {btn:leave} in the menu of the site field in the navigation pane, beside {btn:side.allSites}, offers to release everything you still hold.",
    ],
    causes: [
      "BACnetIO asks before writing: a higher priority holds another value, so yours would not act. The priorities in the details show who holds what.",
      "Error from the device: BACnetIO shows its reason, for example no write access or a wrong password, and keeps it in the log.",
      "The value goes back: another system, such as the building management, writes it again at the same or a higher priority.",
      "The point is overridden: a hand switch on site acts, and the priorities act again only once it ends.",
    ],
  },
  points: {
    title: "Read a device's points",
    intro: "A device's data points stand in a list, grouped by plant part where the names are paths, otherwise by kind. The chosen point stands beside it with its value live, who holds it and every property.",
    steps: [
      "Choose the device in the list and press {btn:dev.openPoints}. BACnetIO reads its points and shows how far it is.",
      "Find points with {btn:filter}, or show only some with the views, such as {btn:view.faults} or {btn:view.overridden}, or with {btn:filter.types}.{keys: Ctrl+F goes to the search.}",
      "Choose a point: its value follows live, its priorities show who holds it, and every property of the object stands under {btn:act.technical}.",
      "{btn:readAgain}, {btn:live.off}, {btn:compare.menu}, {btn:export} and {btn:dev.details} stand in the title bar. {btn:view.label} above the list holds the grouping, {btn:groups.open}, {btn:groups.close}, {btn:many.select} and {btn:winners.read}.",
    ],
    causes: [
      "Reading takes long: a device without ReadPropertyMultiple, or one on MS/TP, is asked one value at a time.",
      "A point shows an error: the device answered that property with an error. The details name its reason.",
      "The groups do not fit the plant: {btn:grouping.open} groups the site's points by a pattern of your own.",
    ],
  },
  bbmd: {
    title: "A BBMD in another subnet",
    intro: "A BBMD passes broadcasts between subnets. BACnetIO registers at it as a foreign device, and the BBMD passes the Who-Is on to the plant.",
    steps: [
      "Open {btn:side.searchSettings}.",
      "Enter the BBMD's address under {btn:bbmd}, for example 10.20.0.10, with :port if it does not use 47808.",
      "Press {btn:searchWithSettings}.",
      "To see how the BBMDs are set up, open a BBMD's {btn:dev.details} (click it in the navigation pane, or {btn:dev.details} in the title bar) and press {btn:bbmd.read}. BACnetIO only reads its tables and never changes them.",
    ],
    causes: [
      "The BBMD refused the registration: it may not take foreign devices, or its table of them is full.",
      "The BBMD does not answer: check its address and port, and that a firewall lets UDP through.",
      "Only part of the plant answers: the BBMDs of the other subnets are missing from each other's tables. {btn:bbmd.read} shows them.",
    ],
  },
  mstp: {
    title: "MS/TP over a USB RS-485 adapter",
    intro: "With a USB RS-485 adapter, BACnetIO works directly on an MS/TP trunk (Windows and Linux). It first listens without sending anything, then joins the token ring.",
    steps: [
      "Connect the adapter to the trunk (A to A, B to B) and plug it into this computer.",
      "Open {btn:side.searchSettings} and choose {btn:link.mstp} under {btn:link.title}. Choose the adapter under {btn:mstp.port}.",
      "Leave {btn:mstp.speed} at {btn:mstp.findSpeed} and press {btn:mstp.listen}. BACnetIO finds the speed, the stations and a free address for itself.",
      "Press {btn:mstp.join}. The devices on the trunk are read, written and recorded as on IP.",
      "When you are done, press {btn:mstp.leave} in the navigation pane: it frees the port.",
    ],
    causes: [
      "No port found: plug in the adapter and press {btn:mstp.lookAgain}. On Linux your user must be in the group dialout once.",
      "Nothing heard: check the wiring (A and B), the termination and that the adapter sits on the trunk.",
      "Only damaged frames: A and B are possibly swapped, the termination is missing, or the trunk runs at a speed BACnetIO does not try.",
      "No master takes BACnetIO into the token ring: Max_Master may be set too low (1 to 127, at least BACnetIO's own station), so that the masters never poll its address. Listen again and join with the address and the Max_Master offered.",
    ],
  },
  sc: {
    title: "Open a BACnet/SC plant",
    intro: "On BACnet/SC, devices talk through a hub over TLS-encrypted connections. BACnetIO needs three files from the integrator: the site's CA, a certificate for BACnetIO and its private key, often all in one PKCS#12 file.",
    steps: [
      "Open {btn:side.searchSettings} and choose {btn:link.sc} under {btn:link.title}. Enter the hub's address under {btn:sc.hub}.",
      "For {btn:sc.line.ca}, {btn:sc.line.own} and {btn:sc.line.key}, press {btn:sc.choose} and choose the file. A PKCS#12 file fills all three lines at once.",
      "If a file has a password, type it and press {btn:sc.open}. Each line says what BACnetIO found: valid until, expired, not from this CA, does not match.",
      "Press {btn:sc.connect}. The devices on the SC network are read, written and recorded as on IP.",
      "When you are done, press {btn:sc.leave} in the navigation pane.",
    ],
    causes: [
      "No hub answers: check the address and that this device reaches the hub (VPN, firewall, port).",
      "The hub's certificate is not from the site CA: the CA file is the wrong one, or the address is not the hub of this site.",
      "The hub refuses BACnetIO's certificate: it is from another CA, has run out, or the hub does not admit it yet. Ask the integrator.",
      "Key does not match: the key file belongs to another certificate.",
    ],
  },
  watch: {
    title: "Keep an eye on values",
    intro: "The watch list shows points of several devices together, with their values live.",
    steps: [
      "Choose a point in {btn:tab.devices} and press {btn:act.watch}, or choose several {pick} and press {btn:many.watchAll}.",
      "Open {btn:tab.watch} in the navigation pane: the values follow live.",
      "Choose a row to open the point in its device.",
    ],
    causes: [
      "A value stays old: the device does not report changes (COV) and is asked again at intervals.",
    ],
  },
  record: {
    title: "Record values",
    intro: "A recording measures chosen values at an interval or on every change, as charts and as CSV or Excel. It is backed up every minute. After a restart its values are offered again on the recording page, to save as CSV or discard; the recording does not start again by itself.",
    steps: [
      "Choose a point and press {btn:act.record} in its details, or choose several {pick} and press {btn:many.recordAll}.",
      "Open {btn:tab.recording}, choose the interval under {btn:rec.interval} and press {btn:rec.start}.",
      "Look at the charts, one by one or together, and zoom into a time.",
      "Save the values with {btn:rec.export} or {btn:xlsx.recExport}.",
    ],
    causes: [
      "Nothing is measured: the recording only runs after {btn:rec.start}.",
      "A point is polled instead of on change: the device does not report it by itself (COV refused).",
      "Gaps in the chart: the device did not answer at that time.",
    ],
  },
  reference: {
    title: "See what changed, compare two devices",
    intro: "A reference remembers all values of a device, so you see later what changed, for example before and after commissioning. A comparison shows two devices side by side.",
    steps: [
      "Open the device and press {btn:ref.save} under {btn:compare.menu}.",
      "Later, the view {btn:view.changed} shows every point whose value changed since then, with the value it had.",
      "To compare with another device, press {btn:compare.open} under {btn:compare.menu} and choose it. The points are matched by name.",
    ],
    causes: [
      "Everything counts as changed: the reference belongs to another state of the plant. Save a new one.",
      "A comparison shows mostly «not there»: the two devices name their points differently.",
    ],
  },
  exports: {
    title: "Excel, CSV, print, EDE",
    intro: "Every list leaves BACnetIO as a file: CSV and Excel, a page to print or save as PDF, and EDE files for management systems.",
    steps: [
      "The device list and the whole site: {btn:export} in the title bar of the device list, with {btn:export.devices}, {btn:xlsx.devicesExport}, {btn:xlsx.site} and {btn:ede.site}. Devices not read yet are read first; with filters set, only the shown ones, see {guide:filters}.",
      "A device's points: {btn:export} in the title bar of its point list, with Excel and CSV (also with priorities), EDE and its state texts.",
      "To print: {btn:print.open} under {btn:export}, with the list's filter. The print dialog also offers Save as PDF.",
      "The values held and the recording have their own {btn:export} in the title bar, with CSV and Excel.",
    ],
    causes: [
      "The EDE file lacks devices: those that could not be read are left out, and BACnetIO says how many.",
      "The site's files are named after the site: give it a name under {btn:side.allSites} first.",
    ],
  },
  capture: {
    title: "Capture for Wireshark",
    intro: "BACnetIO records its own BACnet traffic as a file that Wireshark opens, without installing anything and without administrator rights. On MS/TP every frame on the trunk is in it.",
    steps: [
      "Open {btn:tab.settings} and, in {btn:capture.title}, press {btn:capture.start}.",
      "Do what you want to look at, for example read a device.",
      "Press {btn:capture.stop}, then {btn:capture.save}, and open the file in Wireshark.",
    ],
    causes: [
      "Traffic of other programs is missing: the capture holds only what BACnetIO sends and receives.",
      "The capture was full: at most 100 000 packets are kept, the oldest are left out.",
    ],
  },
  sites: {
    title: "Keep and open sites",
    intro: "Every search keeps its site: the devices, what was read and the grouping. You open it again later, also without the plant, or hand it on as a file.",
    steps: [
      "Open {btn:side.allSites} under the site's name in the navigation pane.",
      "{btn:sites.rename} gives a site your own name; without one it is named after the network.",
      "{btn:sites.open} shows a site again; {btn:sites.file} saves it, {btn:sites.import} reads one.",
    ],
    causes: [
      "Values are old: an opened site shows what was read then. Search again to read the plant now.",
    ],
  },
  ai: {
    title: "Let an AI program read the plant",
    intro: "An AI program on this computer (Claude Desktop, Claude Code and others) can read what BACnetIO reads. It never writes to the plant by itself. What it reads goes to the AI's provider.",
    steps: [
      "Open {btn:tab.settings} and, in {btn:ai.title}, press {btn:ai.allow}.",
      "Connect your AI program with the command or the address shown there; {btn:ai.copy} copies it.",
      "Ask the AI about the plant. {btn:ai.did} lists what it read; the status bar shows while it reads.",
      "To let the AI propose a write or a release of one point, press {btn:ai.proposeAllow} too. A proposal waits in the status bar: click it, read the AI's reason, press {btn:unlock.allow}, then {btn:ai.pr.write} or {btn:ai.pr.decline}. Nothing is written before.",
      "Press {btn:ai.switchOff} when it is done.",
    ],
    causes: [
      "The AI says it may not propose writes: press {btn:ai.proposeAllow} under {btn:ai.title}. A proposal not decided within 10 minutes lapses.",
      "The AI says AI access is off: it is off until you press {btn:ai.allow}, and after every new installation.",
      "The AI finds no devices: search the site in BACnetIO first; once a connection is open, the AI can search too.",
    ],
  },
  plugins: {
    title: "Extensions",
    intro: "An extension adds a check, a report or a view, one file each (….bacnetio-plugin or ….bacnetio-plugin.html). It reads what BACnetIO reads, but it can never write to the plant.",
    steps: [
      "Open {btn:tab.settings} and, in {btn:plugins.title}, press {btn:plugins.install}. Choose the file.",
      "The extension gets a page in the navigation pane and can mark devices and points in the lists.",
      "Switch it off or remove it in the same place.",
    ],
    causes: [
      "Install only extensions you trust: they see everything BACnetIO reads.",
    ],
  },
  keys: {
    title: "Keys",
    intro: "The keys act everywhere except in an input field.",
  },
};
