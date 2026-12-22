# Tested with

What BACnetIO was tried on, real equipment kept apart from the simulators. A line says only that
this was tried, not that every function was checked; the detailed checks and their results are in
[field-test.md](field-test.md).

## Real equipment

| What | Connection | System | Date or version | Real or simulator |
|------|------------|--------|-----------------|-------------------|
| USB RS-485 adapter WCH CH343 | MS/TP | not recorded | not recorded | real |
| USB RS-485 adapter WCH CH340 | MS/TP | not recorded | not recorded | real |
| Building automation controller (DDC) | MS/TP, directly | not recorded | not recorded | real |
| MS/TP trunk, with a BACnet router to a BACnet/IP network behind it | MS/TP | Windows | field test 15 Dec 2026 | real |
| Building automation controller (DDC) | BACnet/IP over a VPN | not recorded | not recorded | real |
| About 60 devices, among them Belimo VAV controllers and several BACnet routers | BACnet/IP | Windows | field test 17 Dec 2026 | real |

Systems: Windows in the field tests, Linux in development.

## Only against simulators

Not yet tried on real equipment, or not reported:

| What | Connection | System | Date or version | Real or simulator |
|------|------------|--------|-----------------|-------------------|
| Hub and device (`simulated_sc`) | BACnet/SC | Linux | current development | simulator |
| Android app | BACnet/IP over Wi-Fi: open a device by address, read, write and release, exports | Android 15 emulator | 0.8.1, 21 Dec 2026 | emulator against `simulated_plant`; not tried on a real device yet |
| Android app | BACnet/SC: a hub only the Wi-Fi without internet reaches while mobile data is on; search, a value, connected again after the Wi-Fi was off and on | Android 15 emulator | 0.9.0-beta.1, 22 Dec 2026 | emulator against `simulated_sc`; not tried on a real device yet |
| The other simulated devices in [`examples/`](../examples) | BACnet/IP, MS/TP | Linux | current development | simulator |

## Add your result

Open a
[field report](https://github.com/Wobi848/bacnetio/issues/new?template=field-report.yml), also when
everything worked: version, system, connection, what you expected and what happened. Leave out real
site addresses, names and passwords.
