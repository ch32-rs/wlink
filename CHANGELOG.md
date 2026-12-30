# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Report CH32M103G8R6 (chip ID `0x10330700`) in `status` output. It shares the CH32L103 chip ID prefix and flashes as a CH32L103.
- Log the ELF target RISC-V architecture (e.g. `rv32i2p1_m2p0_a2p1_c2p0_zmmul1p0`) when flashing an ELF file.
- Select a specific WCH-Link by USB serial with `-d VID:PID:SERIAL` (the form `probe-rs` uses in `PROBE_RS_PROBE`) or `-d <SERIAL>`. A plain number still selects by index. This stays stable when probes are replugged or a probe is in DAP mode. Probes without a usable serial are selected by index.
- Rewrite the WCH-LinkRV protocol reference as a multi-page mdBook site under `docs/protocol/` (USB transport, frame format, full command and `0x0d` subcommand tables, probe info, ESIG, operation flows, DMI, constants and unverified captures), derived from the implementation instead of the outdated 2023 `protocol.md`. Add a workflow that publishes `docs/` to the `gh-pages` branch for <https://ch32-rs.github.io/wlink/>.
- Support WCH's native Windows driver (`WCHLinkDrv` / `WCHLinkW64.SYS`) on 64-bit Windows: probes bound to it can be opened without replacing the driver with WinUSB/Zadig, are shown by `wlink list`, and are counted by the ambiguous-probe guard. Select them with `-d <INDEX>`: a USB serial selector still requires a WinUSB/libusb driver. The 32-bit CH375 DLL backend remains available on x86 builds and is tried first there.
- Document the Linux udev rule for opening WCH-Link probes as a non-root user in RV, DAP and IAP modes.

### Fixed

- Refuse write-like commands (`flash`, `erase`, `unprotect`, `protect`, `write-reg`, `write-mem`, `reset`, `halt`, `resume`, `set-power`, `sdi-print`, `mode-switch`) when several WCH-Links are attached and no `-d` was given, instead of silently using the first one. The error lists a ready-to-copy `-d` selector per RV-mode probe and a `mode-switch --rv` hint for DAP-mode probes.
- Count probes visible only through the 32-bit Windows CH375 driver; they are offered by index because that backend cannot select by serial.
- Explain the `0x55` protocol error with hints about SWD wiring, target power and `wchisp config enable-debug`.

## [0.1.3] - 2026-10-21

### Added

- Add support for the CH32V407/CH32V467 family (CH32V4X7, riscvchip 0xa6), including chip aliases and DEVID-based package ID reporting.
- Enable SDI print support for the CH32H41x family (CH32H415/CH32H416/CH32H417).
- Enable SDI print support for the `reset` command.
- Add support for the new-generation CH32V205/CH32V203 family (QingKe V3B, riscvchip 0xce), including flashing and CH32V205RCT6 chip ID reporting. Verified against MounRiver Studio traffic captures on a CH32V205RCT6.
- Support CH586/CH587 (chip_id 0xAB) — BLE 5.4 series.
- Support CH570/CH572 (chip_id 0x8B) — BLE series.
- Support CH32M030 (chip_id 0x8E) — motor-control MCU.
- Add support for the CH32X315/CH32X305 family (QingKe V3F, riscvchip 0xe6), including flashing, SDI print and CH32X315MCU6/CCU6/WCU6, CH32X305RCT6 chip ID reporting. Verified on a CH32X315MCU6 with WCH-LinkE firmware v3.6 (older builds spell it `2.22`).
- Report the 480KB code flash size for CH32X3x5 when its ESIG flash size field is unprogrammed (reads as erased flash, `0xE339`), matching WCH-LinkUtility.

### Changed

- Document that CH59x series devices have a broken auto-detect mechanism and may need an explicit `--chip` selection.

### Fixed

- Log CLI timestamps in the local timezone instead of UTC.
- Decode the WCH-Link firmware version from its packed form, so versions above `2.15` are reported correctly.
- Decode CH32V4x7 chip IDs from the DEVID nibble so CH32V407/CH32V467 packages are reported correctly instead of all matching as CH32V407VET.
- Fix Cargo manifest warnings.

## [0.1.2] - 2026-05-01

### Added

- Add experimental CH32H41x support, including CH32H417 flashing, package ID reporting, and CH32H415/CH32H416/CH32H417 chip aliases.
- Include USB serial numbers in probe listing output.

### Changed

- Migrate from rusb to nusb 0.2
- Rename the CH32V007 chip family to CH32V00X.

### Fixed

- Fix compile error on Windows
- Fix CH585 incorrectly reporting itself as CH59x
- Preserve the original attach error details when chip attach fails.
- Preserve option bytes by skipping read-unprotect when flash is already read-unprotected.
- Preserve write-protect cleanup during erase after skipping unnecessary read-unprotect.

## [0.1.1] - 2024-11-15

### Fixed

- Fix ELF firmware parsing error, #77

## [0.1.0] - 2024-11-11

### Added

- Support CH585/CH584, CH32V317, CH32V002/4/5/6/7, CH32M007, #76

## [0.0.9] - 2024-10-03

### Added

- Add functions to control 3.3V and 5V outputs of probe, #72

### Fixed

- Rename ChipUID response to ESignature, #58
- Ensure consistent nanosecond precision in log timestamps, #64

## [0.0.8] - 2024-03-30

### Added

- Add `--watch-serial` for `flash` subcommand, #36
- Add `-o/--out` for `dump` sumcommand, #38
- BREAKING CHANGE: Refactor
- Add Windows native driver support, #39
- Use loaded memory address from ELF file or ihex file
- Add timestamp in serial output

### Fixed

- Merge gaps in firmware sections, #56

### Changed

- No erase by default when flashing

## [0.0.7] - 2023-11-04

### Added

- Dump CSRs using `regs` subcommand
- Show firmware size info when flashing
- Add a progress bar when flashing
- New chip: CH641, a RV32EC chip almost the same as CH32V003
- SDI print support, #34
- Add serial number field to probe

### Fixed

- Bypass attach chip when using special erase in #32

## [0.0.6] - 2023-10-07

### Added

- Add `--speed` option to specify protocol speed
- Add `erase --method power-off` option to support erase with power off
- Add `erase --method pin-rst` option to support erase with RST pin, close #26
- Add a simple chip ID db, now wlink can identify chip type automatically

### Fixed

- Regression in `flash` command
- Use chip type from the protocol, close #25
- Support 2.10 (aka. v30) firmware, close #27
- Fix `--no-detach` option is not working
- Use DMI to read memory, avoid using probe commands

### Changed

- Allow underscore `_` in number literals in command line
- Refine protocol naming
- Add a simple DMI algorithm skeleton

## [0.0.5] - 2023-07-31

### Added

- Support WCH-LinkW, a CH32V208 flasher with wireless connection
- Support WCH-Link firmware 2.9, some raw commands are changed
- Support Flash protect and unprotect (#14)
- Fix stuck for CH5xx devices, due to unsppported read ram rom split command
- Add `--chip` option to specify chip type
- Check probe type when doing mode-switch
- Add support for CH32X035
- Add support for CH59X

### Fixed

- Constraint regs for riscv32ec variant
- Wrong 0x0c command interpretation, this should be a set chip speed command
- Cannot flash CH32V003 (#23). Now wlink won't get info when attaching chip

### Changed

- Refine error messages
- `--address` for flash is now optional, default to device flash start address

## [0.0.4] - 2023-07-01

### Added

- Add `mode-switch` subcommand to switch between RV mode and DAP mode (#3)
- Add `hex`, `ihex` and `elf` format support for `flash` subcommand

### Fixed

- Fix communication parity error of abstractcs register (#16)
- Do not halt when read register

### Changed

- Refine attach chip logic, more robust now
- Refine docs

## [0.0.3] - 2023-03-01

### Added

- Everything just works
