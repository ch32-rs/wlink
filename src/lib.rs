//! The wlink library.

pub mod chips;
pub mod commands;
pub mod dmi;
pub mod error;
pub mod firmware;
pub mod flash_op;
pub mod operations;
pub mod probe;
pub mod regs;
pub mod usb_device;

use clap::{ValueEnum, builder::PossibleValue};
use probe::WchLink;

pub use crate::error::{Error, Result};

/// Currently supported RISC-V chip series/family
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum RiscvChip {
    /// CH32V103 RISC-V3A series
    CH32V103 = 0x01,
    /// CH571/CH573 RISC-V3A BLE 4.2 series
    CH57X = 0x02,
    /// CH565/CH569 RISC-V3A series
    CH56X = 0x03,
    /// CH32V20X RISC-V4B/V4C series
    CH32V20X = 0x05,
    /// CH32V30X RISC-V4C/V4F series, The same as type 5
    CH32V30X = 0x06,
    /// CH583/CH582/CH581 RISC-V4A BLE 5.3 series
    // Use CH582 here as it's the most common one
    CH582 = 0x07,
    /// CH32V003 RISC-V2A series
    CH32V003 = 0x09,
    /// RISC-V EC controller, undocumented.
    /// The only reference I can find is <https://www.wch.cn/news/606.html>.
    CH8571 = 0x0A, // 10,
    /// CH59x RISC-V4C BLE 5.4 series, fallback as CH58X
    /// FIXME: CH585 also reported as this
    CH59X = 0x0B, // 11
    /// CH643 RISC-V4C series, RGB Display Driver MCU
    CH643 = 0x0C, // 12
    /// CH32X035 RISC-V4C USB-PD series, fallback as CH643
    CH32X035 = 0x0D, // 13
    /// CH32L103 RISC-V4C low power series, USB-PD
    CH32L103 = 0x0E, // 14
    /// CH641 RISC-V2A series, USB-PD, fallback as CH32V003
    CH641 = 0x49,
    // Added at 0.1.0
    /// CH585/CH584 RISC-V3C series, BLE 5.4, NFC, USB HS, fallback as CH582
    CH585 = 0x4B,
    /// CH564 RISC-V4J series
    CH564 = 0x0F,
    /// CH32V002/4/5/6/7, CH32M007
    CH32V00X = 0x4E,
    /// CH645, CH653, RISC-V4C
    CH645 = 0x46,
    /// CH32V317 RISC-V4 series
    CH32V317 = 0x86,
    /// CH32V407/CH32V467 RISC-V4 series
    CH32V4X7 = 0xa6,
    /// CH586/CH587 RISC-V BLE 5.4 series, chip_id 0xab
    CH586 = 0xAB,
    /// CH570/CH572 RISC-V BLE series, chip_id 0x8b
    CH570 = 0x8B,
    /// CH32M030 RISC-V motor-control MCU, chip_id 0x8e
    CH32M030 = 0x8E,
    // Cortex-M chips
    CH32F10X = 0x04,
    CH32F20X = 0x08,
    /// CH32H415/CH32H416/CH32H417 RISC-V5F+RISC-V3F series
    CH32H41X = 0xC6,
    /// CH32V205/CH32V203 QingKe V3B series (new generation, USB2.0 HS).
    /// Shares the CH32V203 name with, but is unrelated to, the older CH32V20X family.
    CH32V205 = 0xCE,
    /// CH32X315/CH32X305 RISC-V3F series, USB3.0 SS/USB2.0 HS/USB-PD, multi-channel ADC
    CH32X3X5 = 0xE6,
}

impl ValueEnum for RiscvChip {
    fn value_variants<'a>() -> &'a [Self] {
        &[
            RiscvChip::CH32V103,
            RiscvChip::CH57X,
            RiscvChip::CH56X,
            RiscvChip::CH32V20X,
            RiscvChip::CH32V30X,
            RiscvChip::CH582,
            RiscvChip::CH32V003,
            RiscvChip::CH8571,
            RiscvChip::CH59X,
            RiscvChip::CH643,
            RiscvChip::CH32X035,
            RiscvChip::CH32L103,
            RiscvChip::CH641,
            RiscvChip::CH585,
            RiscvChip::CH564,
            RiscvChip::CH32V00X,
            RiscvChip::CH645,
            RiscvChip::CH32V317,
            RiscvChip::CH32V4X7,
            RiscvChip::CH32H41X,
            RiscvChip::CH32V205,
            RiscvChip::CH586,
            RiscvChip::CH570,
            RiscvChip::CH32M030,
            RiscvChip::CH32X3X5,
        ]
    }

    fn to_possible_value(&self) -> Option<PossibleValue> {
        match self {
            RiscvChip::CH32V103 => Some(PossibleValue::new("CH32V103")),
            RiscvChip::CH57X => Some(PossibleValue::new("CH57X")),
            RiscvChip::CH56X => Some(PossibleValue::new("CH56X")),
            RiscvChip::CH32V20X => Some(PossibleValue::new("CH32V20X")),
            RiscvChip::CH32V30X => Some(PossibleValue::new("CH32V30X")),
            RiscvChip::CH582 => Some(PossibleValue::new("CH582")),
            RiscvChip::CH585 => Some(PossibleValue::new("CH585")),
            RiscvChip::CH32V003 => Some(PossibleValue::new("CH32V003")),
            RiscvChip::CH8571 => Some(PossibleValue::new("CH8571")),
            RiscvChip::CH59X => Some(PossibleValue::new("CH59X")),
            RiscvChip::CH643 => Some(PossibleValue::new("CH643")),
            RiscvChip::CH32X035 => Some(PossibleValue::new("CH32X035")),
            RiscvChip::CH32L103 => Some(PossibleValue::new("CH32L103")),
            RiscvChip::CH641 => Some(PossibleValue::new("CH641")),
            RiscvChip::CH564 => Some(PossibleValue::new("CH564")),
            RiscvChip::CH32V00X => Some(PossibleValue::new("CH32V00X")),
            RiscvChip::CH645 => Some(PossibleValue::new("CH645")),
            RiscvChip::CH32V317 => Some(PossibleValue::new("CH32V317")),
            RiscvChip::CH32V4X7 => {
                Some(PossibleValue::new("CH32V4X7").aliases(["CH32V407", "CH32V467"]))
            }
            RiscvChip::CH32H41X => Some(PossibleValue::new("CH32H41X").aliases([
                "CH32H415",
                "CH32H415REU",
                "CH32H415REU6",
                "CH32H416",
                "CH32H416RDU",
                "CH32H416RDU6",
                "CH32H417",
                "CH32H417QEU",
                "CH32H417QEU6",
                "CH32H417MEU",
                "CH32H417MEU6",
                "CH32H417WEU",
                "CH32H417WEU6",
            ])),
            RiscvChip::CH32V205 => Some(PossibleValue::new("CH32V205").aliases([
                "CH32V205CCT6",
                "CH32V205RCT6",
                "CH32V205VCT6",
                // The new-generation CH32V203CCT6; bare "CH32V203" stays with CH32V20X
                "CH32V203CCT6",
            ])),
            RiscvChip::CH586 => Some(PossibleValue::new("CH586").alias("CH587")),
            RiscvChip::CH570 => Some(PossibleValue::new("CH570").alias("CH572")),
            RiscvChip::CH32M030 => Some(PossibleValue::new("CH32M030")),
            RiscvChip::CH32X3X5 => Some(PossibleValue::new("CH32X3X5").aliases([
                "CH32X315",
                "CH32X315MCU",
                "CH32X315MCU6",
                "CH32X315CCU",
                "CH32X315CCU6",
                "CH32X315WCU",
                "CH32X315WCU6",
                "CH32X305",
                "CH32X305RCT",
                "CH32X305RCT6",
            ])),
            _ => None,
        }
    }

    fn from_str(input: &str, ignore_case: bool) -> std::result::Result<Self, String> {
        let s = if ignore_case {
            input.to_ascii_uppercase()
        } else {
            input.to_string()
        };
        match &*s {
            "CH32V103" => Ok(RiscvChip::CH32V103),
            "CH32V20X" | "CH32V203" | "CH32V208" => Ok(RiscvChip::CH32V20X),
            "CH32V30X" | "CH32V303" | "CH32V305" | "CH32V307" => Ok(RiscvChip::CH32V30X),
            "CH32V317" => Ok(RiscvChip::CH32V317),
            "CH32V4X7" | "CH32V407" | "CH32V467" => Ok(RiscvChip::CH32V4X7),
            "CH32V003" => Ok(RiscvChip::CH32V003),
            "CH32L103" => Ok(RiscvChip::CH32L103),
            // Note that CH32X034 seems never released
            "CH32X0" | "CH32X03X" | "CH32X033" | "CH32X034" | "CH32X035" => Ok(RiscvChip::CH32X035),
            "CH32V002" | "CH32V004" | "CH32V005" | "CH32V006" | "CH32V007" | "CH32M007" => {
                Ok(RiscvChip::CH32V00X)
            }
            "CH565" | "CH569" => Ok(RiscvChip::CH56X),
            "CH57X" | "CH571" | "CH573" => Ok(RiscvChip::CH57X),
            "CH581" | "CH582" | "CH583" => Ok(RiscvChip::CH582),
            "CH584" | "CH585" => Ok(RiscvChip::CH585),
            "CH564" => Ok(RiscvChip::CH564),
            "CH59X" | "CH591" | "CH592" => Ok(RiscvChip::CH59X),
            "CH641" => Ok(RiscvChip::CH641),
            "CH643" => Ok(RiscvChip::CH643),
            "CH645" | "CH653" => Ok(RiscvChip::CH645),
            "CH8571" => Ok(RiscvChip::CH8571),
            "CH56X" => {
                log::warn!(
                    "Ambiguous chip family, assume CH569. use either CH564, CH565 or CH569 instead"
                );
                Ok(RiscvChip::CH56X)
            }
            "CH58X" => {
                log::warn!(
                    "Ambiguous chip family, assume CH582. use either CH582 or CH585 instead"
                );
                Ok(RiscvChip::CH582)
            }
            "CH32H41X" | "CH32H415" | "CH32H415REU" | "CH32H415REU6" | "CH32H416"
            | "CH32H416RDU" | "CH32H416RDU6" | "CH32H417" | "CH32H417QEU" | "CH32H417QEU6"
            | "CH32H417MEU" | "CH32H417MEU6" | "CH32H417WEU" | "CH32H417WEU6" => {
                Ok(RiscvChip::CH32H41X)
            }
            "CH586" | "CH587" => Ok(RiscvChip::CH586),
            "CH570" | "CH572" => Ok(RiscvChip::CH570),
            "CH32M030" => Ok(RiscvChip::CH32M030),
            "CH32V205" | "CH32V205CCT6" | "CH32V205RCT6" | "CH32V205VCT6" | "CH32V203CCT6" => {
                Ok(RiscvChip::CH32V205)
            }
            "CH32X3X5" | "CH32X315" | "CH32X315MCU" | "CH32X315MCU6" | "CH32X315CCU"
            | "CH32X315CCU6" | "CH32X315WCU" | "CH32X315WCU6" | "CH32X305" | "CH32X305RCT"
            | "CH32X305RCT6" => Ok(RiscvChip::CH32X3X5),
            _ => Err(format!("Unknown chip: {}", s)),
        }
    }
}

impl RiscvChip {
    /// Support flash protect commands, and info query commands
    pub fn support_flash_protect(&self) -> bool {
        // 1, 6, 5, 9, 0x49, 0x46, 0x86
        matches!(
            self,
            RiscvChip::CH32V103
                | RiscvChip::CH32V20X
                | RiscvChip::CH32V30X
                | RiscvChip::CH32V003
                | RiscvChip::CH32V00X
                | RiscvChip::CH32L103
                | RiscvChip::CH32X035
                | RiscvChip::CH641
                | RiscvChip::CH645
                | RiscvChip::CH32V317
                | RiscvChip::CH32V4X7
                | RiscvChip::CH32H41X
                | RiscvChip::CH32V205
                | RiscvChip::CH586
                | RiscvChip::CH570
                | RiscvChip::CH32M030
                | RiscvChip::CH32X3X5
        )
    }

    // CH32V208xB, CH32V307, CH32V303RCT6/VCT6
    pub(crate) fn support_ram_rom_mode(&self) -> bool {
        matches!(
            self,
            RiscvChip::CH32V20X | RiscvChip::CH32V30X | RiscvChip::CH32V317 | RiscvChip::CH32V4X7
        )
    }

    /// Support observed MCU Memory Split commands (0x0d/0x17, 0x0d/0x18)
    /// based on verified CH32V30X captures.
    pub(crate) fn support_mcu_mem_split_cmds(&self) -> bool {
        matches!(self, RiscvChip::CH32V30X)
    }

    /// Support legacy RAM/ROM split commands (0x0d/0x04, 0x0d/0x05)
    /// used for CH32V20X memory split configuration.
    pub(crate) fn support_mcu_mem_split_legacy_cmds(&self) -> bool {
        matches!(self, RiscvChip::CH32V20X)
    }

    /// Support config registers, query info(UID, etc.)
    pub fn support_query_info(&self) -> bool {
        !matches!(
            self,
            RiscvChip::CH57X
                | RiscvChip::CH56X
                | RiscvChip::CH582
                | RiscvChip::CH585
                | RiscvChip::CH586
                | RiscvChip::CH570
                | RiscvChip::CH59X
        )
    }

    /// Very unsafe.
    /// This disables the debug interface of the chip.
    /// Command sequence is 810e0101
    pub fn support_disable_debug(&self) -> bool {
        matches!(
            self,
            RiscvChip::CH57X
                | RiscvChip::CH56X
                | RiscvChip::CH582
                | RiscvChip::CH585
                | RiscvChip::CH586
                | RiscvChip::CH570
                | RiscvChip::CH59X
        )
    }

    /// Erase code flash by RST pin or power-off
    pub fn support_special_erase(&self) -> bool {
        !matches!(
            self,
            RiscvChip::CH57X
                | RiscvChip::CH56X
                | RiscvChip::CH582
                | RiscvChip::CH585
                | RiscvChip::CH586
                | RiscvChip::CH570
                | RiscvChip::CH59X
        )
    }

    pub fn support_sdi_print(&self) -> bool {
        // CH641, CH643, CH32V00x, CH32V103, CH32V20x, CH32V30x, CH32X035, CH32L103, CH32V4x7, CH32H41x,
        // CH32X3x5
        matches!(
            self,
            RiscvChip::CH32V003
                | RiscvChip::CH645
                | RiscvChip::CH32V00X
                | RiscvChip::CH32V103
                | RiscvChip::CH32V20X
                | RiscvChip::CH32V30X
                | RiscvChip::CH32X035
                | RiscvChip::CH32L103
                | RiscvChip::CH643
                | RiscvChip::CH641
                | RiscvChip::CH32V317
                | RiscvChip::CH32V4X7
                | RiscvChip::CH32H41X
                | RiscvChip::CH32M030
                | RiscvChip::CH32X3X5
                | RiscvChip::CH585
                | RiscvChip::CH59X
        )
    }

    pub fn is_rv32e(&self) -> bool {
        matches!(
            self,
            RiscvChip::CH32V003 | RiscvChip::CH641 // rv32ec
                | RiscvChip::CH32V00X // rv32emc
        )
    }

    pub fn reset_command(&self) -> crate::commands::Reset {
        match self {
            RiscvChip::CH57X | RiscvChip::CH582 | RiscvChip::CH59X => crate::commands::Reset::Chip,
            _ => crate::commands::Reset::Normal,
        }
    }

    /// Device-specific post init logic
    pub fn do_post_init(&self, probe: &mut WchLink) -> Result<()> {
        match self {
            RiscvChip::CH32V103 => {
                // 81 0d 01 03
                // 81 0d 01 10
                let _ = probe.send_command(commands::RawCommand::<0x0d>(vec![0x03]))?;
                // let _ = probe.send_command(commands::RawCommand::<0x0d>(vec![0x10]))?;
            }
            RiscvChip::CH32V30X | RiscvChip::CH8571 | RiscvChip::CH32V003 => {
                // 81 0d 01 03
                // let _ = probe.send_command(commands::RawCommand::<0x0d>(vec![0x03]))?;
            }
            RiscvChip::CH57X | RiscvChip::CH582 => {
                log::warn!("The debug interface has been opened, there is a risk of code leakage.");
                log::warn!(
                    "Please ensure that the debug interface has been closed before leaving factory!"
                );
            }
            RiscvChip::CH56X => {
                log::warn!("The debug interface has been opened, there is a risk of code leakage.");
                log::warn!(
                    "Please ensure that the debug interface has been closed before leaving factory!"
                );
                // 81 0d 01 04
                // should test return value
                let resp = probe.send_command(commands::RawCommand::<0x0d>(vec![0x04]))?;
                log::debug!("TODO, handle CH56X resp {:?}", resp);
            }
            _ => (),
        }
        Ok(())
    }

    // TODO: CH32V003 has two flash_op for different flash start address
    fn get_flash_op(&self) -> &'static [u8] {
        match self {
            RiscvChip::CH32V003 | RiscvChip::CH641 => &flash_op::CH32V003,
            RiscvChip::CH32V103 => &flash_op::CH32V103,
            RiscvChip::CH32V20X | RiscvChip::CH32V30X => &flash_op::CH32V307,
            RiscvChip::CH56X => &flash_op::CH569,
            RiscvChip::CH57X => &flash_op::CH573,
            RiscvChip::CH582 | RiscvChip::CH59X | RiscvChip::CH585 => &flash_op::CH583,
            RiscvChip::CH8571 => &flash_op::OP8571,
            RiscvChip::CH32X035 | RiscvChip::CH643 => &flash_op::CH643,
            RiscvChip::CH32L103 => &flash_op::CH32L103,
            RiscvChip::CH564 => &flash_op::CH564,
            RiscvChip::CH32V00X => &flash_op::CH32V00X,
            RiscvChip::CH645 => &flash_op::CH645,
            RiscvChip::CH32V317 | RiscvChip::CH32V4X7 => &flash_op::CH32V317,
            RiscvChip::CH32F10X => todo!(),
            RiscvChip::CH32F20X => todo!(),
            RiscvChip::CH32H41X => &flash_op::CH32H417,
            RiscvChip::CH32V205 => &flash_op::CH32V205,
            RiscvChip::CH586 => &flash_op::CH586,
            RiscvChip::CH570 => &flash_op::CH570,
            RiscvChip::CH32M030 => &flash_op::CH32M030,
            // Same FPEC as CH32V317: 4KiB PER sector erase, FTPG + PGSTRT 256-byte fast page
            // program with WRBSY polling. Unlike CH643, bit 18 is BER32 on CH32X3x5, so the
            // CH643 loader (BUF_LOAD at bit 18) must not be used here.
            RiscvChip::CH32X3X5 => &flash_op::CH32V317,
        }
    }
    fn try_from_u8(value: u8) -> Result<Self> {
        match value {
            0x01 => Ok(RiscvChip::CH32V103),
            0x02 => Ok(RiscvChip::CH57X),
            0x03 => Ok(RiscvChip::CH56X),
            0x05 => Ok(RiscvChip::CH32V20X),
            0x06 => Ok(RiscvChip::CH32V30X),
            0x07 => Ok(RiscvChip::CH582),
            0x09 => Ok(RiscvChip::CH32V003),
            0x0A => Ok(RiscvChip::CH8571),
            0x0B => Ok(RiscvChip::CH59X),
            0x0C => Ok(RiscvChip::CH643),
            0x0D => Ok(RiscvChip::CH32X035),
            0x0E => Ok(RiscvChip::CH32L103),
            0x49 => Ok(RiscvChip::CH641),
            0x4B => Ok(RiscvChip::CH585),
            0x0F => Ok(RiscvChip::CH564),
            0x4E => Ok(RiscvChip::CH32V00X),
            0x46 => Ok(RiscvChip::CH645),
            0x86 => Ok(RiscvChip::CH32V317),
            0xa6 => Ok(RiscvChip::CH32V4X7),
            0xAB => Ok(RiscvChip::CH586),
            0x8B => Ok(RiscvChip::CH570),
            0x8E => Ok(RiscvChip::CH32M030),
            0x04 => Ok(RiscvChip::CH32F10X),
            0x08 => Ok(RiscvChip::CH32F20X),
            0xC6 => Ok(RiscvChip::CH32H41X),
            0xCE => Ok(RiscvChip::CH32V205),
            0xE6 => Ok(RiscvChip::CH32X3X5),
            _ => Err(Error::UnknownChip(value)),
        }
    }

    /// Packet data length of data endpoint
    pub fn data_packet_size(&self) -> usize {
        match self {
            RiscvChip::CH32V103 => 128,
            RiscvChip::CH32V003 | RiscvChip::CH641 => 64,
            RiscvChip::CH32M030 => 128,
            _ => 256,
        }
    }

    /// Code flash size in KiB shared by every part of the family, for families whose
    /// ESIG flash size field is left unprogrammed.
    ///
    /// CH32X3x5: ESIG_FLACAP (0x1FFFF7E0) reads as erased flash (0xE339), every
    /// CH32X315/CH32X305 part has 480KiB, and WCH-LinkUtility hardcodes the same
    /// 0x78000 for riscvchip 0xE6.
    pub fn fixed_flash_size_kb(&self) -> Option<u16> {
        match self {
            RiscvChip::CH32X3X5 => Some(480),
            _ => None,
        }
    }

    pub fn code_flash_start(&self) -> u32 {
        match self {
            RiscvChip::CH56X
            | RiscvChip::CH57X
            | RiscvChip::CH582
            | RiscvChip::CH585
            | RiscvChip::CH59X
            | RiscvChip::CH8571 => 0x0000_0000,
            // FIXME(needs hardware): flash base inferred from family
            // behaviour, not yet verified.
            RiscvChip::CH586 | RiscvChip::CH570 => 0x0000_0000,
            RiscvChip::CH32M030 => 0x0800_0000,
            _ => 0x0800_0000,
        }
    }

    // The same as wch-openocd-riscv
    pub fn fix_code_flash_start(&self, start_address: u32) -> u32 {
        let addr = self.code_flash_start() + start_address;
        if addr >= 0x10000000 {
            addr - 0x08000000
        } else {
            addr
        }
    }

    /// pack size for fastprogram
    pub fn write_pack_size(&self) -> u32 {
        match self {
            RiscvChip::CH32V003 | RiscvChip::CH641 | RiscvChip::CH32V00X => 1024,
            _ => 4096,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RiscvChip;

    #[test]
    fn ch32h41x_supports_flash_protect_commands() {
        assert!(RiscvChip::CH32H41X.support_flash_protect());
    }

    #[test]
    fn ch32h41x_supports_sdi_print() {
        assert!(RiscvChip::CH32H41X.support_sdi_print());
    }

    #[test]
    fn ch32h41x_aliases_match_openwch_packages() {
        for alias in [
            "CH32H41X",
            "CH32H415",
            "CH32H415REU",
            "CH32H415REU6",
            "CH32H416",
            "CH32H416RDU",
            "CH32H416RDU6",
            "CH32H417",
            "CH32H417QEU",
            "CH32H417QEU6",
            "CH32H417MEU",
            "CH32H417MEU6",
            "CH32H417WEU",
            "CH32H417WEU6",
        ] {
            assert_eq!(
                <RiscvChip as clap::ValueEnum>::from_str(alias, false),
                Ok(RiscvChip::CH32H41X)
            );
        }
    }

    #[test]
    fn try_from_u8_new_chip_ids() {
        assert!(matches!(
            super::RiscvChip::try_from_u8(0xAB),
            Ok(RiscvChip::CH586)
        ));
        assert!(matches!(
            super::RiscvChip::try_from_u8(0x8B),
            Ok(RiscvChip::CH570)
        ));
        assert!(matches!(
            super::RiscvChip::try_from_u8(0x8E),
            Ok(RiscvChip::CH32M030)
        ));
    }

    #[test]
    fn chip_id_round_trip() {
        // New variants must round-trip back to their chip_id byte.
        assert_eq!(RiscvChip::CH586 as u8, 0xAB);
        assert_eq!(RiscvChip::CH570 as u8, 0x8B);
        assert_eq!(RiscvChip::CH32M030 as u8, 0x8E);
    }

    #[test]
    fn new_chips_data_packet_size() {
        // CH32M030 uses 128-byte data packets; the others use the default.
        assert_eq!(RiscvChip::CH586.data_packet_size(), 256);
        assert_eq!(RiscvChip::CH570.data_packet_size(), 256);
        assert_eq!(RiscvChip::CH32M030.data_packet_size(), 128);
    }

    #[test]
    fn new_chips_write_pack_size_default() {
        assert_eq!(RiscvChip::CH586.write_pack_size(), 4096);
        assert_eq!(RiscvChip::CH570.write_pack_size(), 4096);
        assert_eq!(RiscvChip::CH32M030.write_pack_size(), 4096);
    }

    #[test]
    fn ch32x3x5_decodes_from_riscvchip_0xe6() {
        assert_eq!(RiscvChip::try_from_u8(0xE6).ok(), Some(RiscvChip::CH32X3X5));
        assert_eq!(RiscvChip::CH32X3X5 as u8, 0xE6);
    }

    #[test]
    fn ch32x3x5_capabilities() {
        assert!(RiscvChip::CH32X3X5.support_flash_protect());
        assert!(RiscvChip::CH32X3X5.support_sdi_print());
        assert!(RiscvChip::CH32X3X5.support_query_info());
        // 192K zero-wait + 288K non-zero-wait is fixed, no configurable RAM/ROM split
        assert!(!RiscvChip::CH32X3X5.support_ram_rom_mode());
        assert_eq!(RiscvChip::CH32X3X5.code_flash_start(), 0x0800_0000);
        // Only CH32X3x5 overrides an unprogrammed ESIG flash size.
        for chip in <RiscvChip as clap::ValueEnum>::value_variants() {
            let expected = (*chip == RiscvChip::CH32X3X5).then_some(480);
            assert_eq!(chip.fixed_flash_size_kb(), expected, "{chip:?}");
        }
    }

    #[test]
    fn ch32x3x5_uses_fast_page_program_loader() {
        // CH643 loader drives bit 18 as BUF_LOAD, which is BER32 (32K erase) on CH32X3x5.
        assert_eq!(
            RiscvChip::CH32X3X5.get_flash_op(),
            &crate::flash_op::CH32V317[..]
        );
        assert_ne!(
            RiscvChip::CH32X3X5.get_flash_op(),
            &crate::flash_op::CH643[..]
        );
    }

    #[test]
    fn ch32x3x5_aliases_match_datasheet_packages() {
        let possible_value =
            <RiscvChip as clap::ValueEnum>::to_possible_value(&RiscvChip::CH32X3X5).unwrap();
        for alias in [
            "CH32X3X5",
            "CH32X315",
            "CH32X315MCU",
            "CH32X315MCU6",
            "CH32X315CCU",
            "CH32X315CCU6",
            "CH32X315WCU",
            "CH32X315WCU6",
            "CH32X305",
            "CH32X305RCT",
            "CH32X305RCT6",
        ] {
            assert_eq!(
                <RiscvChip as clap::ValueEnum>::from_str(alias, false),
                Ok(RiscvChip::CH32X3X5)
            );
            assert!(possible_value.matches(alias, false), "{alias}");
        }
    }
}
