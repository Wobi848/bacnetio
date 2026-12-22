// What each button does: its data-act names the entry.

import { useRouteAdapter, useSearchedAdapter } from "./adapter-actions.js";
import { api } from "./api.js";
import { chosenShown, shownDevices } from "./device-filter.js";
import { deviceFilterActions } from "./device-filter-actions.js";
import { copyText } from "./clipboard.js";
import { readBbmdTables } from "./bbmd-actions.js";
import { acknowledgeAlarm, askAcknowledge, askWhoHas, changeInstance, openSingleRead, readWinners, renameDevice, runCommand, sendSingleRead } from "./device-commands.js";
import { editDeviceTiming, find, locate, saveDeviceTiming, saveReference, toggleRequests } from "./device-actions.js";
import { deleteSite, exportSiteEde, exportSiteExcel, groupSite, loadSites, openSite, readAllDevices, stopRunning } from "./site-actions.js";
import { setLanguage, t } from "./i18n.js";
import { focusWithKeyboard } from "./focus.js";
import { headOpen } from "./shell.js";
import { deviceExpanded } from "./tree.js";
import { toggleLiveList } from "./live-list.js";
import { deviceDataShown } from "./points-bar.js";
import { readLists, scanList, stopList, stopLists } from "./list-scan-actions.js";
import { saveGroupBy, savePriorityGrid, savePropertyNames } from "./memory.js";
import { shutDetails, editDay, editProperty, releaseHeld, releaseHere, releaseOneHeld, releaseOther, releaseProposed, setClock, showTechnical, writeDay, writeProperty, writeProposed, writeValue } from "./object-actions.js";
import { saveFile } from "./file-actions.js";
import { printPage } from "./print.js";
import { installPlugin, removePlugin, switchPlugin } from "./plugin-actions.js";
import { clearValues, discardEarlier, recordHere, recordingRequest, removeRecorded, setRecordMode, startRecording } from "./recording-actions.js";
import { chooseLink, leaveTrunk, listenAgainAfterLoss, listenToTrunk, loadSerialPorts, searchOnTrunk, searchTrunkAgain } from "./mstp-actions.js";
import { forgetScKey, leaveSc, openScFile, searchOnSc } from "./sc-actions.js";
import { setAccent, setBackground, setTheme } from "./settings.js";
import { jumpToGroup, toggleSettingsFold } from "./settings-layout.js";
import { toggleExplanations, toggleFold } from "./search-folds.js";
import { openSiteOf, siteName } from "./sites.js";
import { chooseCompare, openComparedPoint, readBoth, startCompare } from "./compare-actions.js";
import { switchAiAccess, switchAiProposals } from "./ai-access-actions.js";
import { declineProposal, openProposal } from "./ai-proposal-actions.js";
import { shownProposal } from "./ai-access.js";
import { activityActions, showAiActivity } from "./activity-actions.js";
import { messagesActions } from "./messages-actions.js";
import { captureRequest } from "./capture-actions.js";
import { openChangeMany, writeMany } from "./change-many-actions.js";
import { pickGroup, pickNone, pickShown, recordChosen, showDeviceData, togglePicked, togglePickedDevice, toggleSelecting, watchChosen } from "./selection-actions.js";
import { nextSort } from "./sorting.js";
import { checkForUpdate, setUpdateCheck } from "./update.js";
import { noTableFilter, TABLE_FILTERS } from "./table-filter.js";
import { forgetDeviceReads, go, render, state, toast } from "./store.js";
import { unwatch, unwatchHere, watchHere } from "./watch-actions.js";
import { chooseNode, closeMenu, enter, leaveArea, leaveSite, openPrint, showDevice, showSite, startRename } from "./navigation.js";

/** Which sort each table keeps. */
const SORTS = { devices: "deviceSort", points: "pointSort", problems: "problemSort", watch: "watchSort" };

/** The chosen device's name as last read, to start a new one from. */
const deviceNameNow = () => (state.scan.devices ?? []).find((device) => device.instance === state.selectedDevice)?.name ?? "";

export const actions = {
  "use-route-adapter": useRouteAdapter,
  "use-searched-adapter": useSearchedAdapter,
  ...activityActions,
  ...deviceFilterActions,
  ...messagesActions,
  // with MS/TP chosen, searching again searches the trunk bacnetio is on
  find: () => {
    forgetDeviceReads();
    // a trunk whose adapter is gone cannot be searched: the way back is listening
    if (state.link === "mstp" && state.mstp.trunk?.adapter_lost) listenAgainAfterLoss();
    else if (state.link === "mstp" && state.mstp.trunk) searchTrunkAgain();
    // on an SC network a new search goes through its hub again
    else if (state.link === "sc" && state.sc.view?.hub) searchOnSc();
    else find();
  },
  locate: () => locate(),
  network: () => { state.menu = state.menu === "network" ? null : "network"; render(); focusWithKeyboard("subnet"); },
  "locate-menu": () => { state.menu = state.menu === "locate" ? null : "locate"; render(); focusWithKeyboard("locate-address"); },
  "close-menu": () => closeMenu(),
  "search-fold": (element) => { toggleFold(state, element); render(); },
  explanations: () => { toggleExplanations(state); render(); },
  "settings-fold": (element) => { toggleSettingsFold(state, element.dataset.fold, element.dataset.openFirst === "true"); render(); },
  "settings-jump": (element) => jumpToGroup(state, element.dataset.group),
  link: (element) => chooseLink(element.dataset.link),
  "mstp-ports": () => loadSerialPorts(),
  "mstp-listen": () => listenToTrunk(),
  "mstp-search": () => { forgetDeviceReads(); searchOnTrunk(); },
  "mstp-leave": () => {
    if (state.held.length) { state.mstp.leaving = true; render(); } else leaveTrunk();
  },
  "mstp-leave-anyway": () => leaveTrunk(),
  "mstp-way-back": () => listenAgainAfterLoss(),
  "sc-open": (el) => openScFile(el.dataset.line),
  "sc-search": () => { forgetDeviceReads(); searchOnSc(); },
  "sc-leave": () => {
    if (state.held.length) { state.sc.leaving = true; render(); } else leaveSc();
  },
  "sc-leave-anyway": () => leaveSc(),
  "sc-forget-key": () => forgetScKey(),
  "toggle-head": () => { state.headOpen = !headOpen(state); render(); },
  // the adapter is chosen in the search settings: open them with the choice in focus
  "focus-adapter": () => {
    state.menu = "network";
    render();
    document.getElementById("adapter")?.focus();
  },
  go: (element) => enter(element.dataset.area),
  "tree-site": () => showSite(),
  "tree-device": (element) => {
    const instance = Number(element.dataset.device);
    // a click on the row of the open device also toggles it, before its points load so they do not
    // delay it; Open in the context menu only opens
    if (!element.onlyOpen && state.device?.instance === instance) state.treeOpen[instance] = !deviceExpanded(state, instance);
    leaveArea();
    state.node = null;
    state.selectedPoint = null;
    state.object = null;
    // one chosen row is the point just shown, which the device data replace; several chosen rows are
    // work not to lose (another device clears them when it opens)
    if (state.selected.length < 2) state.selected = [];
    showDevice(instance);
    // after the start of opening, which clears it for another device; below 1200 px the data cover
    // the list and open by *Device data* in the title bar, so a click in the navigation only opens the device
    if (matchMedia("(min-width: 1200px)").matches) state.deviceData = true;
    render();
  },
  "tree-type": async (element) => {
    leaveArea();
    await showDevice(Number(element.dataset.device));
    state.node = null;
    state.pointTypes = [Number(element.dataset.type)];
    render();
  },
  "tree-node": (element) => { leaveArea(); chooseNode(element); },
  "tree-toggle": (element) => {
    const device = element.dataset.device;
    state.treeOpen[device] = element.getAttribute("aria-expanded") !== "true";
    render();
  },
  // the toggle in the title bar; at phone width the details cover the page, where *Back* shuts them
  "device-details": () => {
    if (deviceDataShown(state)) { state.detailOpen = false; state.deviceData = false; render(); return; }
    showDeviceData();
  },
  "day-edit": (element) => editDay(Number(element.dataset.day)),
  "day-cancel": () => { state.editDay = null; render(); },
  "day-write": () => writeDay(),
  "all-rows": () => { state.allRows = true; render(); },
  "live-list": () => toggleLiveList(),
  "grouping-edit": () => {
    state.groupingEdit = openSiteOf(state)?.grouping ?? "";
    state.menu = null;
    render();
    document.getElementById("grouping-pattern")?.focus();
  },
  // spaces count in a pattern: only one of nothing else is none
  "grouping-save": () => groupSite(openSiteOf(state).name, state.groupingEdit.trim() ? state.groupingEdit : null),
  "grouping-auto": () => groupSite(openSiteOf(state).name, null),
  "grouping-cancel": () => { state.groupingEdit = null; render(); },
  "one-open": () => openSingleRead(),
  "one-send": () => sendSingleRead(),
  "one-close": () => { state.singleRead = null; render(); },
  "timing-edit": () => editDeviceTiming(),
  "timing-save": () => saveDeviceTiming(),
  "timing-clear": () => saveDeviceTiming(true),
  "timing-cancel": () => { state.timingEdit = null; render(); },
  "list-scan": () => scanList(),
  "list-stop": () => stopList(),
  "compare-start": () => startCompare(),
  "compare-choose": (element) => chooseCompare(Number(element.dataset.device)),
  "compare-view": (element) => { state.compare.view = element.dataset.view; render(); },
  "compare-read": () => readBoth(),
  "compare-close": () => { state.compare = null; render(); },
  "compare-open": (element) => openComparedPoint(Number(element.dataset.device), element.dataset.key),
  "select-toggle": () => toggleSelecting(),
  "pick-point": (element) => togglePicked(element.dataset.key),
  "pick-device": (element) => togglePickedDevice(Number(element.dataset.device)),
  "pick-shown": () => pickShown(),
  "pick-group": (element) => pickGroup(element.dataset.group),
  "pick-none": () => pickNone(),
  "many-open": () => openChangeMany(),
  "many-ask": () => { state.changeMany.phase = "confirm"; render(); },
  "many-back": () => { state.changeMany.phase = "edit"; render(); },
  "many-write": () => writeMany(),
  "many-stop": () => { state.changeMany.stopping = true; render(); },
  "many-close": () => { state.changeMany = null; render(); },
  "ai-switch": (element) => switchAiAccess(element.dataset.on === "true"),
  "ai-show-activity": () => showAiActivity(),
  "ai-propose-switch": (element) => switchAiProposals(element.dataset.on === "true"),
  "ai-proposal-open": (element) => openProposal(Number(element.dataset.id)),
  "ai-proposal-decline": (element) => declineProposal(Number(element.dataset.id)),
  "ai-proposal-write": () => {
    const proposal = shownProposal(state);
    if (!proposal) return;
    if (proposal.kind === "release") releaseProposed(proposal);
    else writeProposed(proposal);
  },
  "copy-text": (element) => copyText(element.dataset.text, t("ai.copied")),
  "capture-start": () => captureRequest("start"),
  "capture-stop": () => captureRequest("stop"),
  "capture-clear": () => captureRequest("clear"),
  "print-open": () => openPrint(),
  "print-now": () => printPage(),
  "print-close": () => { state.printing = false; render(); },
  "compare-menu": () => { state.menu = state.menu === "compare" ? null : "compare"; render(); },
  "view-menu": () => { state.menu = state.menu === "view" ? null : "view"; render(); },
  "export-priorities": () => { state.exportPriorities = !state.exportPriorities; render(); },
  "areas-menu": () => { state.menu = state.menu === "areas" ? null : "areas"; render(); },
  "types-menu": () => { state.menu = state.menu === "types" ? null : "types"; render(); },
  "groups-all": (element) => {
    state.groupsOpen = {};
    state.groupsDefault = element.dataset.open === "true";
    state.menu = null;
    render();
  },
  "property-names": (element) => {
    state.propertyNames = element.dataset.names;
    savePropertyNames(state.propertyNames);
    render();
  },
  "properties-other": () => {
    state.propertiesOther = !state.propertiesOther;
    render();
  },
  "group-by": (element) => {
    state.groupBy = element.dataset.by;
    saveGroupBy(state.groupBy);
    render();
  },
  "live-mode": (element) => {
    state.liveModes[`${state.device.instance}:${state.object.type}:${state.object.instance}`] = element.dataset.mode;
    state.liveSource = null;
    render();
  },
  "priority-grid": () => {
    state.priorityGrid = !state.priorityGrid;
    savePriorityGrid(state.priorityGrid);
    render();
  },
  "copy-name": (element) => copyText(element.dataset.name, t("copied")),
  "note-details": (element) => {
    const key = element.dataset.note;
    state.noteDetails = state.noteDetails.includes(key) ? state.noteDetails.filter((open) => open !== key) : [...state.noteDetails, key];
    render();
    // the redraw replaced the button: a keyboard user stays on it
    [...document.querySelectorAll("[data-act=note-details]")].find((button) => button.dataset.note === key)?.focus();
  },
  "hide-notes": () => {
    state.notesHidden = true;
    render();
    document.querySelector(".notes-chip")?.focus();
  },
  "show-notes": () => {
    state.notesHidden = false;
    go("workspace");
    document.querySelector(".strip.note [data-act=hide-notes]")?.focus();
  },
  "toggle-commands": () => { state.commandsOpen = !state.commandsOpen; render(); },
  "read-winners": () => readWinners(),
  "bbmd-read": () => readBbmdTables(),
  "property-edit": (element) => editProperty(element.dataset.property),
  "property-cancel": () => { state.editProperty = null; render(); },
  "property-write": () => writeProperty(),
  "site-open": (element) => { state.menu = null; openSite(element.dataset.name); },
  "site-ask-delete": (element) => { state.deletingSite = element.dataset.name; render(); },
  "site-delete": () => deleteSite(state.deletingSite),
  "site-keep": () => { state.deletingSite = null; render(); },
  "site-rename": (element) => startRename(element.dataset.name),
  // the site field: the known sites to switch to, fetched again while it opens
  "site-menu": () => {
    state.menu = state.menu === "sites" ? null : "sites";
    render();
    document.querySelector(".site-choices [aria-checked=true], .site-choices button")?.focus();
    if (state.menu === "sites") loadSites();
  },
  // the page of all sites; a site without a name has its name field ready to type there
  "sites-all": async () => {
    state.menu = null;
    go("sites");
    await loadSites();
    const unnamed = state.sites.find((site) => site.open && !siteName(site));
    if (unnamed) startRename(unnamed.name);
  },
  "site-rename-cancel": () => { state.renamingSite = null; render(); },
  // a new site starts with a search; the network form says where
  "site-new": () => { enter("workspace"); actions.network(); },
  // on a phone the guide stands below the list: it comes into view when chosen
  "help-guide": (element) => {
    state.helpGuide = element.dataset.guide;
    if (state.area === "help") render();
    else enter("help");
    document.getElementById("help-guide")?.scrollIntoView({ block: "nearest" });
  },
  // a guide only opens the place of its first step, it never acts
  "help-go": (element) => {
    const target = element.dataset.target;
    if (target === "network") actions["site-new"]();
    else if (target === "sites") actions["sites-all"]();
    else enter(target);
  },
  "export-menu": () => { state.menu = state.menu === "export" ? null : "export"; render(); },
  "lists-menu": () => { state.menu = state.menu === "lists" ? null : "lists"; render(); },
  "lists-all": () => readLists(),
  "lists-chosen": () => readLists(chosenShown(state)),
  "lists-shown": () => readLists(shownDevices(state).map((device) => device.instance)),
  "lists-stop": () => stopLists(),
  "stop-running": () => stopRunning(),
  "read-all": () => readAllDevices().then((failed) => { if (failed) toast(t("ede.siteFailed", { n: failed }), true); }),
  "choose-priority": (element) => { state.writePriority = Number(element.dataset.priority); render(); },
  "confirm-yes": () => (state.confirm.kind === "write" ? writeValue(true) : releaseHere(state.confirm.priority, true, state.confirm.proposal)),
  "confirm-no": () => { state.confirm = null; render(); },
  "watch-add": () => watchHere(),
  "watch-chosen": () => watchChosen(),
  "record-chosen": () => recordChosen(),
  "watch-remove-here": () => unwatchHere(),
  "watch-remove": (element) => unwatch(Number(element.dataset.index)),
  leave: () => {
    state.menu = null;
    if (state.held.length) { state.leaving = true; render(); return; }
    leaveSite();
  },
  "leave-stay": () => { state.leaving = false; render(); },
  "leave-release": async () => {
    await releaseHeld([...state.held]);
    state.leaving = false;
    if (state.held.length) { render(); return; }
    leaveSite();
  },
  "open-device": (element) => showDevice(Number(element.dataset.id)),
  "shut-detail": shutDetails,
  "close-detail": () => { state.detailOpen = false; state.deviceData = false; render(); },
  "close-device-data": () => { state.detailOpen = false; state.deviceData = false; render(); },
  reload: () => showDevice(state.device.instance, true),
  "ref-save": () => saveReference(),
  sort: (element) => {
    const list = SORTS[element.dataset.list];
    state[list] = nextSort(state[list], element.dataset.key);
    render();
  },
  "point-view": (element) => { state.pointView = element.dataset.view; render(); },
  "point-type": (element) => {
    const type = Number(element.dataset.type);
    state.pointTypes = state.pointTypes.includes(type) ? state.pointTypes.filter((chosen) => chosen !== type) : [...state.pointTypes, type];
    render();
  },
  "filter-remove": (element) => {
    const kind = element.dataset.kind;
    if (kind === "search") state.filter = "";
    if (kind === "view") state.pointView = "all";
    if (kind === "type") state.pointTypes = state.pointTypes.filter((type) => type !== Number(element.dataset.value));
    render();
  },
  "alarms-all": () => { state.alarmsAll = !state.alarmsAll; render(); },
  "table-view": (element) => { state[TABLE_FILTERS[element.dataset.list]].view = element.dataset.view; render(); },
  "table-clear": (element) => { state[TABLE_FILTERS[element.dataset.list]] = noTableFilter(); render(); },
  "filters-clear": () => {
    state.filter = "";
    state.pointView = "all";
    state.pointTypes = [];
    render();
  },
  "ask-write": () => { state.asking = true; render(); },
  "ask-properties": () => { state.asking = "properties"; render(); },
  "ask-clock": () => { state.asking = "clock"; render(); },
  "ask-command": (element) => { state.asking = `cmd:${element.dataset.command}`; render(); },
  "unlock-clock": () => { state.writeUnlocked = true; render(); },
  "unlock-command": () => { state.writeUnlocked = true; render(); },
  "run-command": (element) => runCommand(element.dataset.command),
  "unlock-ack": (element) => {
    state.writeUnlocked = true;
    acknowledgeAlarm(Number(element.dataset.type), Number(element.dataset.instance));
  },
  "alarm-ack": (element) => askAcknowledge(Number(element.dataset.type), Number(element.dataset.instance)),
  "who-has": () => askWhoHas(),
  "ask-instance": () => { state.asking = "instance"; render(); },
  "ask-name": () => { state.asking = "name"; state.newName = deviceNameNow(); render(); },
  "unlock-name": () => { state.writeUnlocked = true; render(); },
  "change-name": () => renameDevice(),
  "unlock-instance": () => { state.writeUnlocked = true; render(); },
  "change-instance": () => changeInstance(),
  "cancel-write": () => { state.asking = false; render(); },
  unlock: () => { state.writeUnlocked = true; state.asking = false; render(); },
  write: () => writeValue(),
  release: (element) => releaseHere(Number(element.dataset.priority)),
  "release-other": (element) => releaseOther(Number(element.dataset.priority)),
  "save-file": () => saveFile(),
  "release-held": (element) => releaseOneHeld(element.dataset.held),
  "release-all": () => releaseHeld([...state.held]),
  technical: () => showTechnical(),
  "set-clock": () => setClock(),
  requests: () => toggleRequests(),
  "site-ede": () => exportSiteEde(),
  "site-excel": () => exportSiteExcel(),
  "rec-add": () => recordHere(true),
  "rec-remove-here": () => recordHere(false),
  "rec-remove": (element) => removeRecorded(element.dataset.key),
  "rec-mode": (element) => setRecordMode(element.dataset.key, element.dataset.mode),
  "rec-interval": (element) => {
    state.recordInterval = Number(element.dataset.seconds);
    if (state.recording?.running) recordingRequest(() => api.recordStart(state.recordInterval));
    else render();
  },
  "rec-view": (element) => { state.recView = element.dataset.view; render(); },
  "rec-window": (element) => {
    state.recWindow = element.dataset.minutes ? Number(element.dataset.minutes) : null;
    state.recZoom = null;
    render();
  },
  "rec-zoom-out": () => { state.recZoom = null; render(); },
  "rec-clear": () => { state.clearAsking = true; render(); },
  "rec-clear-yes": () => { state.clearAsking = false; clearValues(); },
  "rec-clear-keep": () => { state.clearAsking = false; render(); },
  "rec-start": () => { state.clearAsking = false; startRecording(state.recordInterval); },
  "rec-stop": () => recordingRequest(() => api.recordStop()),
  "rec-earlier-ask": (element) => { state.earlierAsking = Number(element.dataset.id); render(); },
  "rec-earlier-keep": () => { state.earlierAsking = null; render(); },
  "rec-earlier-discard": (element) => discardEarlier(Number(element.dataset.id)),
  language: (element) => { setLanguage(element.dataset.code); render(); },
  theme: (element) => { setTheme(element.dataset.theme); render(); },
  "update-check": (element) => setUpdateCheck(element.dataset.on === "true"),
  "update-now": () => checkForUpdate(true),
  "update-details": () => { state.updateDetails = !state.updateDetails; render(); },
  "plugin-switch": (element) => switchPlugin(element.dataset.id, element.dataset.on === "true"),
  "plugin-remove": (element) => { state.pluginRemoving = element.dataset.id; render(); document.querySelector(".modal-box button")?.focus(); },
  "plugin-remove-yes": (element) => removePlugin(element.dataset.id),
  "plugin-remove-no": () => { state.pluginRemoving = null; render(); },
  "plugin-replace-yes": () => installPlugin(state.pluginReplacing.file, true),
  "plugin-replace-no": () => { state.pluginReplacing = null; render(); },
  accent: (element) => { setAccent(element.dataset.accent); render(); },
  background: (element) => { setBackground(element.dataset.scheme, element.dataset.background); render(); },
};
