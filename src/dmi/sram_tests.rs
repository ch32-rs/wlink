//! Exercise the public dump path without opening a physical probe.
use super::*;
use crate::{RiscvChip, commands::Speed, usb_device::USBDeviceBackend};

const X5: u32 = 0x11223344;
const X6: u32 = 0x55667788;

#[derive(Debug, Default, PartialEq)]
enum Fault {
    #[default]
    None,
    Restore,
    Resume,
    WriteBusy,
    WriteFailed,
    NotAttached,
}

#[derive(Debug)]
struct MockDm {
    halted: bool,
    x5: u32,
    x6: u32,
    data: u32,
    abstractcs: u32,
    fault: Fault,
    controls: Vec<u32>,
    reply: [u8; 9],
}

impl MockDm {
    fn session(halted: bool, fault: Fault) -> ProbeSession {
        let device = Box::new(Self {
            halted,
            x5: X5,
            x6: X6,
            data: 0,
            abstractcs: 0,
            fault,
            controls: Vec::new(),
            reply: [0; 9],
        });
        ProbeSession {
            probe: WchLink {
                attached_chip_id: 0,
                device,
                info: Default::default(),
            },
            chip_family: RiscvChip::CH582,
            speed: Speed::High,
        }
    }

    fn write(&mut self, addr: u8, value: u32) {
        if addr == regs::DMCONTROL {
            self.controls.push(value);
        }
        match (addr, value) {
            (regs::DMCONTROL, 0x80000001) => self.halted = true,
            (regs::DMCONTROL, 0x40000001) => {
                assert_eq!((self.x5, self.x6), (X5, X6), "resume before restore");
                assert!(
                    self.controls
                        .ends_with(&[0x20000001, 0x80000001, 0x80000001, 1, 0x40000001])
                );
                self.halted = self.fault == Fault::Resume;
            }
            (regs::DMCONTROL, 1 | 0x20000001) => (),
            (regs::DMDATA0, _) => self.data = value,
            (regs::DMABSTRACTCS, 0x700) => self.abstractcs = 0,
            (regs::DMPROGBUF0, 0x0002a303) | (regs::DMPROGBUF1, 0x00100073) => (),
            (regs::DMCOMMAND, command) => {
                assert!(self.halted);
                assert_eq!(self.abstractcs, 0);
                match command {
                    0x00221005 => self.data = self.x5,
                    0x00221006 => self.data = self.x6,
                    0x00231005 if self.fault == Fault::Restore => (),
                    0x00231005 => self.x5 = self.data,
                    0x00231006 => self.x6 = self.data,
                    0x00271005 => {
                        self.x5 = self.data;
                        match self.x5 {
                            0x200067fc | 0x20017ffc | 0x2001fffc | 0x20007000 => {
                                self.x6 = 0x5aa55aa5
                            }
                            0x20007004 => self.x6 = 0x53353832,
                            0x20007008 => self.abstractcs = 5 << 8, // bus error
                            other => panic!("wrong load address {other:#x}"),
                        }
                    }
                    _ => panic!("unexpected command {command:#x}"),
                }
            }
            _ => panic!("unexpected DMI write {addr:#x} = {value:#x}"),
        }
    }
}

impl USBDeviceBackend for MockDm {
    fn open_nth(_: u16, _: u16, _: usize) -> Result<Box<dyn USBDeviceBackend>> {
        unreachable!()
    }

    fn write_endpoint(&mut self, ep: u8, buf: &[u8]) -> Result<()> {
        assert_eq!(ep, 1);
        assert_eq!(&buf[..3], &[0x81, 0x08, 6], "expected DMI, not bulk");
        let addr = buf[3];
        let data = match (buf[8], addr) {
            (1, regs::DMCONTROL) => 1,
            (1, regs::DMSTATUS) => {
                if self.halted {
                    0x300
                } else {
                    0xc00
                }
            }
            (1, regs::DMABSTRACTCS) => self.abstractcs,
            (1, regs::DMDATA0) => self.data,
            (2, _) => {
                let value = u32::from_be_bytes(buf[4..8].try_into().unwrap());
                // Consume the fault so a replay would incorrectly succeed.
                if matches!(
                    self.fault,
                    Fault::WriteBusy | Fault::WriteFailed | Fault::NotAttached
                ) {
                    self.reply = match std::mem::take(&mut self.fault) {
                        Fault::WriteBusy => [0x82, 8, 6, addr, 0, 0, 0, 0, 3],
                        Fault::WriteFailed => [0x82, 8, 6, addr, 0, 0, 0, 0, 2],
                        Fault::NotAttached => [0x82, 8, 6, 0x7d, 255, 255, 255, 255, 3],
                        _ => unreachable!(),
                    };
                    return Ok(());
                }
                self.write(addr, value);
                0
            }
            _ => panic!("unexpected DMI operation {buf:x?}"),
        };
        self.reply = [0x82, 0x08, 6, addr, 0, 0, 0, 0, 0];
        self.reply[4..8].copy_from_slice(&data.to_be_bytes());
        Ok(())
    }

    fn read_endpoint(&mut self, ep: u8, buf: &mut [u8]) -> Result<usize> {
        assert_eq!(ep, 0x81);
        buf[..9].copy_from_slice(&self.reply);
        Ok(9)
    }
}

#[test]
fn sram_dump_preserves_running_and_halted_states_even_on_load_error() {
    for halted in [true, false] {
        let mut sess = MockDm::session(halted, Fault::None);
        assert_eq!(
            sess.read_memory(0x20007000, 8).unwrap(),
            [0xa5, 0x5a, 0xa5, 0x5a, 0x32, 0x38, 0x35, 0x53]
        );
        let data = sess.read_memory(0x20007001, 3).unwrap();
        assert_eq!(data, [0x5a, 0xa5, 0x5a, 0x32]);
        assert_eq!(
            sess.probe.read_dmi_reg::<Dmstatus>().unwrap().allhalted(),
            halted
        );
        assert!(matches!(
            sess.read_memory(0x20007004, 8),
            Err(Error::AbstractCommandError(AbstractcsCmdErr::Bus))
        ));
        assert_eq!(
            sess.probe.read_dmi_reg::<Dmstatus>().unwrap().allhalted(),
            halted
        );
        if halted {
            assert_eq!(sess.read_reg(0x1005).unwrap(), X5);
            assert_eq!(sess.read_reg(0x1006).unwrap(), X6);
        }
    }
}

#[test]
fn failed_x5_restore_still_restores_x6_and_prevents_resume() {
    let mut sess = MockDm::session(false, Fault::Restore);
    assert!(matches!(
        sess.read_memory(0x20007000, 4),
        Err(Error::RegisterRestore(_))
    ));
    assert!(sess.probe.read_dmi_reg::<Dmstatus>().unwrap().allhalted());
    assert_eq!(sess.read_reg(0x1006).unwrap(), X6);
}

#[test]
fn ch585_and_ch592_load_the_last_word_without_crossing_sram() {
    for (chip, last) in [
        (RiscvChip::CH585, 0x2001fffc),
        (RiscvChip::CH59X, 0x200067fc),
    ] {
        let mut sess = MockDm::session(true, Fault::None);
        sess.chip_family = chip;
        assert_eq!(
            sess.read_memory(last, 4).unwrap(),
            0x5aa55aa5u32.to_le_bytes()
        );
        assert!(sess.read_memory(last, 5).is_err());
        assert!(sess.read_memory(last + 1, 1).is_err());
    }
}

#[test]
fn identified_ch584_has_a_smaller_window_than_ch585() {
    let mut sess = MockDm::session(true, Fault::None);
    sess.chip_family = RiscvChip::CH585;
    sess.probe.attached_chip_id = 0x84000000;
    assert_eq!(
        sess.read_memory(0x20017ffc, 4).unwrap(),
        0x5aa55aa5u32.to_le_bytes()
    );
    assert!(sess.read_memory(0x20017ffc, 8).is_err());
    assert!(sess.read_memory(0x20018000, 4).is_err());
}

#[test]
fn resume_failure_is_secondary_to_a_load_error() {
    for addr in [0x20007000, 0x20007008] {
        let mut sess = MockDm::session(false, Fault::Resume);
        let error = sess.read_memory(addr, 4).unwrap_err();
        if addr == 0x20007000 {
            assert!(matches!(error, Error::Timeout));
        } else {
            assert!(matches!(
                error,
                Error::AbstractCommandError(AbstractcsCmdErr::Bus)
            ));
        }
        assert!(sess.probe.read_dmi_reg::<Dmstatus>().unwrap().is_halted());
    }
}

#[test]
fn inconsistent_dmstatus_never_confirms_a_transition() {
    for bits in [0, 0x100, 0x200, 0x400, 0x800, 0x700, 0xe00, 0xf00, u32::MAX] {
        let status = Dmstatus::from(bits);
        assert!(!status.is_halted() && !status.is_running());
    }
    assert!(Dmstatus::from(0x300).is_halted());
    assert!(Dmstatus::from(0xc00).is_running());
}

#[test]
fn dmi_word_reads_validate_alignment_and_overflow_before_loading() {
    let mut sess = MockDm::session(true, Fault::None);
    for (addr, len) in [(0x20007001, 4), (0x20007000, 3), (0xfffffffc, 8)] {
        assert!(matches!(
            sess.read_memory_by_dmi(addr, len),
            Err(Error::Custom(_))
        ));
    }
}

#[test]
fn dmi_write_rejects_unsuccessful_replies_without_replaying() {
    let write = |fault| {
        MockDm::session(true, fault)
            .probe
            .dmi_write(regs::DMDATA0, 42)
    };
    assert!(matches!(write(Fault::WriteBusy), Err(Error::Busy)));
    assert!(matches!(write(Fault::WriteFailed), Err(Error::DmiFailed)));
    assert!(matches!(write(Fault::NotAttached), Err(Error::NotAttached)));
}

#[test]
fn attach_failure_honors_detach_policy() {
    use std::{cell::Cell, rc::Rc};

    #[derive(Debug, Default)]
    struct MismatchedChip {
        detached: Rc<Cell<bool>>,
        reply: Vec<u8>,
    }
    impl USBDeviceBackend for MismatchedChip {
        fn open_nth(_: u16, _: u16, _: usize) -> Result<Box<dyn USBDeviceBackend>> {
            unreachable!()
        }
        fn write_endpoint(&mut self, ep: u8, buf: &[u8]) -> Result<()> {
            assert_eq!(ep, 1);
            self.reply = match buf {
                [0x81, 0x0c, 2, 7, 1] => vec![0x82, 0x0c, 1, 1],
                [0x81, 0x0d, 1, 2] => vec![0x82, 0x0d, 5, 0x4b, 0x85, 0, 0, 0],
                [0x81, 0x0d, 1, 0xff] => {
                    self.detached.set(true);
                    vec![0x82, 0x0d, 1, 0xff]
                }
                _ => panic!("unexpected command {buf:x?}"),
            };
            Ok(())
        }
        fn read_endpoint(&mut self, ep: u8, buf: &mut [u8]) -> Result<usize> {
            assert_eq!(ep, 0x81);
            buf[..self.reply.len()].copy_from_slice(&self.reply);
            Ok(self.reply.len())
        }
    }
    for cleanup in [false, true] {
        let device = MismatchedChip::default();
        let detached = device.detached.clone();
        let probe = WchLink {
            attached_chip_id: 0,
            device: Box::new(device),
            info: Default::default(),
        };
        let result =
            ProbeSession::attach_with_cleanup(probe, Some(RiscvChip::CH582), Speed::High, cleanup);
        assert!(matches!(
            result,
            Err(Error::ChipMismatch(RiscvChip::CH582, RiscvChip::CH585))
        ));
        assert_eq!(detached.get(), cleanup);
    }
}
