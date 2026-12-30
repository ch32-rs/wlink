use std::{thread::sleep, time::Duration};

use anyhow::Result;
use wlink::{
    RiscvChip, commands,
    dmi::DebugModuleInterface,
    firmware::{Firmware, read_firmware_from_file},
    operations::ProbeSession,
    probe::WchLink,
    regs,
    usb_device::DeviceSelector,
};

use clap::{Parser, Subcommand};
use clap_verbosity_flag::{InfoLevel, Verbosity};

#[derive(clap::Parser)]
#[command(author, version, about, long_about = None)]
struct Cli {
    /// Which probe to operate on: an index from `wlink list`, or a stable
    /// `VID:PID:SERIAL` (same form as probe-rs' PROBE_RS_PROBE)
    #[arg(long, short = 'd', value_name = "INDEX|VID:PID:SERIAL")]
    device: Option<DeviceSelector>,

    #[command(flatten)]
    verbose: Verbosity<InfoLevel>,

    /// Skip detach after the operation (detach can resume a halted target)
    #[arg(long, global = true, default_value = "false")]
    no_detach: bool,

    /// Specify the chip type
    #[arg(long, global = true, ignore_case = true)]
    chip: Option<RiscvChip>,

    /// Connection Speed
    #[arg(long, global = true, default_value = "high")]
    speed: crate::commands::Speed,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum EraseMode {
    /// Erase code flash by power off, the probe will power off the target chip
    PowerOff,
    /// Erase code flash by RST pin, the probe will active the nRST line. Requires a RST pin connection
    PinRst,
    /// Erase code flash by probe command
    Default,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum ResetMode {
    /// Quit reset
    Quit,
    /// Reset and run
    Run,
    /// Reset and halt
    Halt,
    /// Reset DM(Debug module)
    Dm,
}

#[derive(Subcommand)]
enum Commands {
    /// Dump memory region
    Dump {
        /// Start address
        #[arg(value_parser = parse_number)]
        address: u32,

        /// Length in bytes, will be rounded up to the next multiple of 4
        #[arg(value_parser = parse_number)]
        length: u32,

        /// Write the dumped memory region to a file
        #[arg(short = 'o', long = "out")]
        filename: Option<String>,
    },
    /// Dump registers
    Regs {},
    /// Erase flash
    Erase {
        /// Erase mode
        #[arg(long, default_value = "default")]
        method: EraseMode,
    },
    /// Program the code flash
    Flash {
        /// Address in u32
        #[arg(short, long, value_parser = parse_number)]
        address: Option<u32>,
        /// Erase flash before flashing
        #[arg(long, short, default_value = "false")]
        erase: bool,
        /// Do not reset and run after flashing
        #[arg(long, short = 'R', default_value = "false")]
        no_run: bool,
        /// Enable SDI print after reset
        #[arg(long, default_value = "false")]
        enable_sdi_print: bool,
        /// Open serial port(print only) after reset
        #[arg(long, default_value = "false")]
        watch_serial: bool,
        /// Path to the firmware file to flash
        path: String,
    },
    /// Unlock flash
    Unprotect {},
    /// Protect flash
    Protect {},
    /// Force set register
    WriteReg {
        /// Reg in u16
        #[arg(value_parser = parse_number)]
        reg: u32,
        /// Value in u32
        #[arg(value_parser = parse_number)]
        value: u32,
    },
    /// Force write a memory word
    WriteMem {
        /// Address in u32
        #[arg(value_parser = parse_number)]
        address: u32,
        /// Value in u32
        #[arg(value_parser = parse_number)]
        value: u32,
    },
    /// Halts the MCU
    Halt {},
    /// Resumes the MCU
    Resume {},
    /// Reset the MCU
    Reset {
        /// Reset mode
        #[arg(default_value = "quit")]
        mode: ResetMode,
        /// Enable SDI print after reset
        #[arg(long, default_value = "false")]
        enable_sdi_print: bool,
        /// Open serial port(SDI print) after reset
        #[arg(long, default_value = "false")]
        watch_serial: bool,
    },
    /// Debug, check status
    Status {},
    /// Switch mode from RV to DAP or vice versa
    ModeSwitch {
        #[arg(long)]
        rv: bool,
        #[arg(long)]
        dap: bool,
    },
    /// List probes
    List {},
    /// Enable or disable power output
    SetPower {
        #[command(subcommand)]
        cmd: commands::control::SetPower,
    },
    /// SDI virtual serial port,
    #[command(subcommand)]
    SdiPrint(SdiPrint),
    Dev {},
}

#[derive(clap::Subcommand, PartialEq, Clone, Copy, Debug)]
pub enum SdiPrint {
    /// Enable SDI print, implies --no-detach
    Enable,
    /// Disable SDI print
    Disable,
}

impl SdiPrint {
    pub fn is_enable(&self) -> bool {
        *self == SdiPrint::Enable
    }
}

impl Commands {
    /// Whether this command writes to the chip or changes its state, and thus
    /// must not pick a probe by enumeration order. Read-only commands
    /// (`dump`, `regs`, `status`, `list`, `dev`) are safe with any probe.
    fn requires_explicit_probe(&self) -> bool {
        match self {
            Self::Flash { .. }
            | Self::Erase { .. }
            | Self::Unprotect {}
            | Self::Protect {}
            | Self::WriteReg { .. }
            | Self::WriteMem { .. }
            | Self::Halt {}
            | Self::Resume {}
            | Self::Reset { .. }
            | Self::ModeSwitch { .. }
            | Self::SetPower { .. }
            | Self::SdiPrint(_) => true,
            Self::Dump { .. } | Self::Regs {} | Self::Status {} | Self::List {} | Self::Dev {} => {
                false
            }
        }
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    // init simplelogger
    // log timestamps in the local timezone instead of UTC,
    // silently falling back to UTC if the local offset is unavailable
    let log_config = simplelog::ConfigBuilder::new()
        .set_time_offset_to_local()
        .unwrap_or_else(|builder| builder)
        .build();
    simplelog::TermLogger::init(
        cli.verbose.log_level_filter(),
        log_config,
        simplelog::TerminalMode::Mixed,
        simplelog::ColorChoice::Auto,
    )
    .expect("initialize simple logger");

    // Without `-d`, commands that write to the chip or change its state use
    // whichever probe enumerates first. Refuse that when several probes are
    // attached, so the wrong board is never modified. Read-only commands keep
    // the historical behaviour.
    if needs_explicit_probe(&cli.device, &cli.command) {
        let choices = WchLink::probe_choices().map_err(|e| {
            anyhow::anyhow!(
                "cannot enumerate WCH-Link probes ({e}); refusing to continue without an explicit probe. \
                 Pass `-d <INDEX>` or `-d VID:PID:<SERIAL>` to select one"
            )
        })?;
        wlink::probe::ensure_unambiguous_probe(&choices)?;
    }

    // No `-d` keeps the historical "first probe" behaviour.
    let device = cli.device.unwrap_or(DeviceSelector::Index(0));
    let mut will_detach = !cli.no_detach;

    match cli.command {
        None => {
            WchLink::list_probes()?;

            println!("No command given, use --help for help.");
            println!("hint: use `wlink status` to get started.");
        }
        Some(Commands::ModeSwitch { rv, dap }) => {
            WchLink::list_probes()?;
            log::warn!("This is an experimental feature, better use the WCH-LinkUtility!");
            if !(rv ^ dap) {
                println!("Please choose one mode to switch, either --rv or --dap");
            } else if dap {
                WchLink::switch_from_rv_to_dap(device)?;
            } else {
                WchLink::switch_from_dap_to_rv(device)?;
            }
        }
        Some(Commands::List {}) => {
            WchLink::list_probes()?;
        }
        Some(Commands::SetPower { cmd }) => {
            WchLink::set_power_output_enabled(device, cmd)?;
        }

        Some(Commands::Erase { method }) if method != EraseMode::Default => {
            // Special handling for non-default erase: bypass attach chip
            // So a chip family info is required, no detection
            let chip_family = cli.chip.ok_or(wlink::Error::Custom(
                "--chip required to do a special erase".into(),
            ))?;

            let mut probe = WchLink::open_nth(device)?;
            log::info!("Erase chip by {:?}", method);
            match method {
                EraseMode::PowerOff => {
                    ProbeSession::erase_flash_by_power_off(&mut probe, chip_family)?;
                }
                EraseMode::PinRst => {
                    log::warn!("Code flash erase by RST pin requires a RST pin connection");
                    ProbeSession::erase_flash_by_rst_pin(&mut probe, chip_family)?;
                }
                _ => unreachable!(),
            }
        }
        Some(command) => {
            let mut probe = WchLink::open_nth(device)?;
            // AttachChip itself can halt the hart. A previous "wlink halt"
            // leaves a live debug session which OptEnd would otherwise resume.
            if will_detach && preserve_dump_halt(&command, cli.chip, &mut probe) {
                will_detach = false;
            }
            let mut sess =
                ProbeSession::attach_with_cleanup(probe, cli.chip, cli.speed, will_detach)?;

            // Run the command first, then always detach when required, even
            // when it failed: skipping OptEnd leaves the probe in a state
            // where the next attach may be refused. The command's own error
            // stays the primary one.
            let dispatch_result = run_command(&mut sess, command, &mut will_detach);
            if will_detach && let Err(detach_err) = sess.detach_chip() {
                match dispatch_result {
                    Err(e) => {
                        log::warn!("Detach also failed: {detach_err}");
                        return Err(e);
                    }
                    Ok(()) => return Err(detach_err.into()),
                }
            }
            dispatch_result?;
        }
    }

    Ok(())
}

fn preserve_dump_halt(
    command: &Commands,
    chip: Option<RiscvChip>,
    probe: &mut impl DebugModuleInterface,
) -> bool {
    // Auto-detection must reach AttachChip without any prior DMI traffic.
    let (Commands::Dump { address, .. }, Some(chip)) = (command, chip) else {
        return false;
    };
    if !chip
        .dmi_sram_range()
        .is_some_and(|range| range.contains(address))
    {
        return false;
    }
    match probe.read_dmi_reg::<regs::Dmstatus>() {
        Ok(status) => status.is_halted(),
        // This is only a hint. Many probes cannot serve DMI until attached.
        Err(e) => {
            log::debug!("Pre-attach DMSTATUS unavailable: {e}");
            false
        }
    }
}

fn run_command(sess: &mut ProbeSession, command: Commands, will_detach: &mut bool) -> Result<()> {
    match command {
        Commands::Dev {} => {
            // dev only
        }
        Commands::Dump {
            address,
            length,
            filename,
        } => {
            log::info!("Requesting {length} bytes at 0x{address:08x}");

            let out = sess.read_memory(address, length).inspect_err(|e| {
                if matches!(e, wlink::Error::RegisterRestore(..)) {
                    *will_detach = false;
                }
            })?;

            if let Some(fname) = filename {
                std::fs::write(&fname, &out)?;
                log::info!("{} bytes written to file {}", out.len(), &fname);
            } else {
                println!(
                    "{}",
                    nu_pretty_hex::config_hex(
                        &out,
                        nu_pretty_hex::HexConfig {
                            title: true,
                            ascii: true,
                            address_offset: address as _,
                            ..Default::default()
                        },
                    )
                );
            }
        }
        Commands::Regs {} => {
            log::info!("Dump GPRs");
            sess.dump_regs()?;
            sess.dump_pmp_csrs()?;
        }
        Commands::WriteReg { reg, value } => {
            let regno = reg as u16;
            log::info!("Set reg 0x{:04x} to 0x{:08x}", regno, value);
            sess.write_reg(regno, value)?;
        }
        Commands::WriteMem { address, value } => {
            log::info!("Write memory 0x{:08x} to 0x{:08x}", value, address);
            sess.write_mem32(address, value)?;
        }
        Commands::Halt {} => {
            log::info!("Halt MCU");
            sess.reset_debug_module()?;
            sess.ensure_mcu_halt()?;

            *will_detach = false; // detach will resume the MCU

            let dmstatus: regs::Dmstatus = sess.probe.read_dmi_reg()?;
            log::info!("{dmstatus:#x?}");
        }
        Commands::Resume {} => {
            log::info!("Resume MCU");
            sess.ensure_mcu_resume()?;

            let dmstatus: regs::Dmstatus = sess.probe.read_dmi_reg()?;
            log::info!("{dmstatus:#?}");
        }
        Commands::Erase { method } => {
            log::info!("Erase Flash...");
            match method {
                EraseMode::Default => {
                    sess.erase_flash()?;
                }
                _ => unreachable!(),
            }
            log::info!("Erase done");
        }
        Commands::Flash {
            address,
            erase,
            no_run,
            path,
            enable_sdi_print,
            watch_serial,
        } => {
            sess.dump_info()?;

            if erase {
                log::info!("Erase Flash");
                sess.erase_flash()?;
            }

            let firmware = read_firmware_from_file(path)?;

            match firmware {
                Firmware::Binary(data) => {
                    let start_address =
                        address.unwrap_or_else(|| sess.chip_family.code_flash_start());
                    log::info!("Flashing {} bytes to 0x{:08x}", data.len(), start_address);
                    sess.write_flash(&data, start_address)?;
                }
                Firmware::Sections(sections) => {
                    // Flash section by section
                    if address.is_some() {
                        log::warn!("--address is ignored when flashing ELF or ihex");
                    }
                    for section in sections {
                        let start_address = sess.chip_family.fix_code_flash_start(section.address);
                        log::info!(
                            "Flashing {} bytes to 0x{:08x}",
                            section.data.len(),
                            start_address
                        );
                        sess.write_flash(&section.data, start_address)?;
                    }
                }
            }

            log::info!("Flash done");

            sleep(Duration::from_millis(500));

            if !no_run {
                log::info!("Now reset...");
                sess.soft_reset()?;
                if enable_sdi_print {
                    sess.set_sdi_print_enabled(true)?;

                    *will_detach = false;
                    log::info!("Now connect to the WCH-Link serial port to read SDI print");
                }
                if watch_serial {
                    wlink::probe::watch_serial()?;
                } else {
                    sleep(Duration::from_millis(500));
                }
            }
        }
        Commands::Unprotect {} => {
            log::info!("Unprotect Flash");
            sess.unprotect_flash()?;
        }
        Commands::Protect {} => {
            log::info!("Protect Flash");
            sess.protect_flash()?;
        }
        Commands::Reset {
            mode,
            enable_sdi_print,
            watch_serial,
        } => {
            log::info!("Reset {:?}", mode);
            match mode {
                ResetMode::Quit => {
                    sess.probe.send_command(commands::Reset::Soft)?;
                }
                ResetMode::Run => {
                    sess.ensure_mcu_resume()?;
                }
                ResetMode::Halt => {
                    sess.ensure_mcu_halt()?;

                    *will_detach = false; // detach will resume the MCU
                }
                ResetMode::Dm => {
                    sess.reset_debug_module()?;

                    *will_detach = false; // detach will resume the MCU
                }
            }
            sleep(Duration::from_millis(500));
            if enable_sdi_print {
                sess.set_sdi_print_enabled(true)?;
                *will_detach = false;
                log::info!("Now connect to the WCH-Link serial port to read SDI print");
            }
            if watch_serial {
                wlink::probe::watch_serial()?;
            } else {
                sleep(Duration::from_millis(300));
            }
        }
        Commands::Status {} => {
            sess.dump_info()?;
            sess.dump_core_csrs()?;
            sess.dump_dmi()?;
        }
        Commands::SdiPrint(v) => match v {
            // By enabling SDI print and modifying the _write function called by printf in the mcu code,
            // the WCH-Link can be used to read data from the debug interface of the mcu
            // and print it to the serial port of the WCH-Link instead of using its UART peripheral.
            // An example can be found here:
            // https://github.com/openwch/ch32v003/tree/main/EVT/EXAM/SDI_Printf/SDI_Printf
            SdiPrint::Enable => {
                log::info!("Enabling SDI print");
                sess.set_sdi_print_enabled(true)?;
                *will_detach = false;
                log::info!("Now you can connect to the WCH-Link serial port");
            }
            SdiPrint::Disable => {
                log::info!("Disabling SDI print");
                sess.set_sdi_print_enabled(false)?;
            }
        },
        _ => unreachable!("unimplemented command"),
    }

    Ok(())
}

/// Whether this invocation would operate on a probe chosen by enumeration
/// order alone, i.e. a write-like command without `-d`.
fn needs_explicit_probe(device: &Option<DeviceSelector>, command: &Option<Commands>) -> bool {
    device.is_none()
        && command
            .as_ref()
            .is_some_and(Commands::requires_explicit_probe)
}

pub fn parse_number(s: &str) -> std::result::Result<u32, String> {
    let s = s.replace('_', "").to_lowercase();
    if let Some(hex_str) = s.strip_prefix("0x") {
        Ok(
            u32::from_str_radix(hex_str, 16)
                .unwrap_or_else(|_| panic!("error while parsing {s:?}")),
        )
    } else if let Some(bin_str) = s.strip_prefix("0b") {
        Ok(u32::from_str_radix(bin_str, 2).unwrap_or_else(|_| panic!("error while parsing {s:?}")))
    } else {
        Ok(s.parse().expect("must be a number"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn sram_dump_checks_for_a_previous_halt_before_attach() {
        struct PriorStatus(Option<wlink::Result<u32>>);
        impl DebugModuleInterface for PriorStatus {
            fn dmi_read(&mut self, reg: u8) -> wlink::Result<u32> {
                assert_eq!(reg, regs::DMSTATUS);
                self.0.take().expect("unexpected pre-attach DMI read")
            }
            fn dmi_nop(&mut self) -> wlink::Result<()> {
                unreachable!()
            }
            fn dmi_write(&mut self, _: u8, _: u32) -> wlink::Result<()> {
                unreachable!()
            }
        }

        for (name, address) in [
            ("CH582", "0x20007000"),
            ("CH583", "0x20007000"),
            ("CH585", "0x2001fffc"),
            ("CH592", "0x200067fc"),
            ("CH59X", "0x20000000"),
        ] {
            let cli = Cli::try_parse_from(["wlink", "--chip", name, "dump", address, "4"]).unwrap();
            let dump = cli.command.unwrap();
            let check =
                |status| preserve_dump_halt(&dump, cli.chip, &mut PriorStatus(Some(status)));
            assert!(check(Ok(0x300)));
            for bits in [0, 0x100, 0x200, 0xc00, 0xf00] {
                assert!(!check(Ok(bits)));
            }
            for e in [
                wlink::Error::NotAttached,
                wlink::Error::Timeout,
                wlink::Error::Busy,
                wlink::Error::DmiFailed,
                wlink::Error::Protocol(0x55, vec![]),
                wlink::Error::Driver,
            ] {
                assert!(!check(Err(e)));
            }
            assert!(!preserve_dump_halt(&dump, None, &mut PriorStatus(None)));
            assert!(!preserve_dump_halt(
                &dump,
                Some(RiscvChip::CH57X),
                &mut PriorStatus(None)
            ));
        }
        let flash =
            Cli::try_parse_from(["wlink", "--chip", "CH582", "dump", "0x7000", "16"]).unwrap();
        assert!(!preserve_dump_halt(
            &flash.command.unwrap(),
            flash.chip,
            &mut PriorStatus(None)
        ));
    }

    #[test]
    fn erase_by_power_off_accepts_a_probe_rs_selector() {
        // Regression: `-d` used to be an Option<usize>, so this exact command
        // line was rejected by clap with "invalid digit found in string".
        let cli = Cli::try_parse_from([
            "wlink",
            "-d",
            "1a86:8010:D7708F065C7F",
            "erase",
            "--method",
            "power-off",
            "--chip",
            "CH32H41X",
        ])
        .expect("the reported command line should parse");

        assert_eq!(
            cli.device,
            Some(DeviceSelector::Serial("D7708F065C7F".into()))
        );
        assert_eq!(cli.chip, Some(RiscvChip::CH32H41X));
        assert!(matches!(
            cli.command,
            Some(Commands::Erase {
                method: EraseMode::PowerOff
            })
        ));
    }

    #[test]
    fn device_still_accepts_an_index_and_a_bare_serial() {
        let cli = Cli::try_parse_from(["wlink", "-d", "2", "status"]).unwrap();
        assert_eq!(cli.device, Some(DeviceSelector::Index(2)));

        let cli = Cli::try_parse_from(["wlink", "-d", "D7708F065C7F", "status"]).unwrap();
        assert_eq!(
            cli.device,
            Some(DeviceSelector::Serial("D7708F065C7F".into()))
        );

        let cli = Cli::try_parse_from(["wlink", "status"]).unwrap();
        assert_eq!(cli.device, None);
    }

    #[test]
    fn malformed_device_selector_has_a_useful_error() {
        let err = Cli::try_parse_from(["wlink", "-d", "1a86:8010", "status"])
            .err()
            .expect("an incomplete selector should be rejected");
        assert!(
            err.to_string().contains("expected INDEX or VID:PID:SERIAL"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn write_like_commands_require_an_explicit_probe() {
        // Commands that write to the chip or change its state must not pick a
        // probe by enumeration order.
        for args in [
            vec!["wlink", "flash", "firmware.bin"],
            vec!["wlink", "erase"],
            vec!["wlink", "erase", "--method", "power-off"],
            vec!["wlink", "unprotect"],
            vec!["wlink", "protect"],
            vec!["wlink", "write-reg", "0x1000", "0"],
            vec!["wlink", "write-mem", "0x08000000", "0"],
            vec!["wlink", "halt"],
            vec!["wlink", "resume"],
            vec!["wlink", "reset"],
            vec!["wlink", "set-power", "enable3v3"],
            vec!["wlink", "mode-switch", "--rv"],
            vec!["wlink", "sdi-print", "enable"],
        ] {
            let cli = Cli::try_parse_from(args.clone()).unwrap();
            assert!(
                needs_explicit_probe(&cli.device, &cli.command),
                "{args:?} should require an explicit probe"
            );
        }

        // An explicit index or serial names the probe, so no check is needed.
        for selector in ["0", "1a86:8010:D7708F065C7F"] {
            let cli =
                Cli::try_parse_from(["wlink", "-d", selector, "flash", "firmware.bin"]).unwrap();
            assert!(
                !needs_explicit_probe(&cli.device, &cli.command),
                "{selector} should count as an explicit selection"
            );
        }

        // Read-only commands keep the historical first-probe behaviour.
        for args in [
            vec!["wlink", "status"],
            vec!["wlink", "list"],
            vec!["wlink", "dump", "0x08000000", "16"],
            vec!["wlink", "regs"],
            vec!["wlink", "dev"],
        ] {
            let cli = Cli::try_parse_from(args.clone()).unwrap();
            assert!(
                !needs_explicit_probe(&cli.device, &cli.command),
                "{args:?} should not be guarded"
            );
        }
    }
}
