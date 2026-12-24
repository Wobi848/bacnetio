# Browser tests of the interface

The tests start the two simulated devices from `examples/` on loopback addresses (`127.0.0.2` and
`127.0.0.3`, port 47809), then per test a fresh bacnetio with an empty data folder and the hidden
`--test-loopback` switch, operate the interface like a user and check the result. No real network
and no administrator rights are needed. On Linux they also start `simulated_mstp`, an MS/TP device on a
pseudo-terminal, and hand its name to bacnetio in `BACNETIO_TEST_SERIAL`; elsewhere the MS/TP test
has nothing to listen to and passes without checking. `simulated_sc`, a BACnet/SC hub with a device
on `wss://localhost:47443/`, writes its certificate files into a folder the tests find in
`BACNETIO_TEST_SC_DIR`, the hub's address in `BACNETIO_TEST_SC_HUB`. `88-simulated-site` starts
`simulated_site`, about sixty devices partly behind routers, for itself on `127.0.1.1` and the
addresses after it, and ends it afterwards.

```sh
cargo build --all-targets
npm i -D playwright && npx playwright install chromium firefox webkit   # once
node tests/ui/run.mjs            # all
node tests/ui/run.mjs layout     # only tests with "layout" in their name or file name
BACNETIO_TEST_PART=1/2 node tests/ui/run.mjs   # every second test; 2/2 runs the others (as CI does)
```

Playwright already installed elsewhere: `PLAYWRIGHT=/path/to/node_modules/playwright`.
Firefox or the Safari engine: `BACNETIO_TEST_BROWSER=firefox` or `webkit`.
Several runs at the same time: `BACNETIO_TEST_PORT=<first web port>` (default 18400).
After a failure there is a screenshot in the temp folder (`bacnetio-ui-<file>.png`), and the
output lists the page's last failed requests and those still without an answer.

`27-layout.test.mjs` checks every page in every language, at phone, two medium and a wide width, in
light and dark, before the first search and with a controller of 170+ points and long names. It
fails on controls outside the window, cut off buttons, states or chips, and sideways scrolling.

WebKit sometimes fails a page load with "encountered an internal error" when it loads many pages in
a row. `load()` and `reload()` in `helpers.mjs` try exactly that again (twice at most); use them
instead of `page.goto` and `page.reload`. WebKit also sometimes never finishes a load after many in one page (the server answers at once and
the cause is not proven; it is probably WebKit with the CPU busy): a test that visits many pages
loads once per language or state and moves by the address's `#` part (`location.hash`) in between.

The app redraws its HTML at any time, so `page.focus` can focus an element that is replaced a moment
later. `focusOn(page, selector or locator)` in `helpers.mjs` finds and focuses in one step and
checks that the element has the focus; use it instead of `page.focus` and `locator.focus`.

Loopback addresses other than 127.0.0.1 exist on Linux out of the box; on macOS add them first
(`sudo ifconfig lo0 alias 127.0.0.2` and `127.0.0.3`). Windows runs the tests in WSL.
