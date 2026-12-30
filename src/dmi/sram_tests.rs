//! Exercise the public dump path without opening a physical probe.
use super::*;
use crate::{RiscvChip, commands::Speed, usb_device::USBDeviceBackend};

const X5: u32 = 0x11223344;
const X6: u32 = 0x55667788;

#[derive(Debug)]
struct MockDm {
    halted: bool,
    x5: u32,
    x6: u32,
    data: u32,
    abstractcs: u32,
    fail_restore: bool,
    reply: [u8; 9],
}

impl MockDm {
    fn session(halted: bool, fail_restore: bool) -> ProbeSession {
        let device = Box::new(Self {
            halted,
            x5: X5,
            x6: X6,
            data: 0,
            abstractcs: 0,
            fail_restore,
            reply: [0; 9],
        });
        ProbeSession {
            probe: WchLink {
                device,
                info: Default::default(),
            },
            chip_family: RiscvChip::CH582,
            speed: Speed::High,
        }
    }

    fn write(&mut self, addr: u8, value: u32) {
        match (addr, value) {
            (regs::DMCONTROL, 0x80000001) => self.halted = true,
            (regs::DMCONTROL, 0x40000001) => {
                assert_eq!((self.x5, self.x6), (X5, X6), "resume before restore");
                self.halted = false;
            }
            (regs::DMCONTROL, 1) => (),
            (regs::DMDATA0, _) => self.data = value,
            (regs::DMABSTRACTCS, 0x700) => self.abstractcs = 0,
            (regs::DMPROGBUF0, 0x0002a303) | (regs::DMPROGBUF1, 0x00100073) => (),
            (regs::DMCOMMAND, command) => {
                assert!(self.halted);
                assert_eq!(self.abstractcs, 0);
                match command {
                    0x00221005 => self.data = self.x5,
                    0x00221006 => self.data = self.x6,
                    0x00231005 if self.fail_restore => (),
                    0x00231005 => self.x5 = self.data,
                    0x00231006 => self.x6 = self.data,
                    0x00271005 => {
                        self.x5 = self.data;
                        match self.x5 {
                            0x20007000 => self.x6 = 0x5aa55aa5,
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
                self.write(addr, u32::from_be_bytes(buf[4..8].try_into().unwrap()));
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
        let mut sess = MockDm::session(halted, false);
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
    let mut sess = MockDm::session(false, true);
    assert!(matches!(
        sess.read_memory(0x20007000, 4),
        Err(Error::RegisterRestore(_))
    ));
    assert!(sess.probe.read_dmi_reg::<Dmstatus>().unwrap().allhalted());
    assert_eq!(sess.read_reg(0x1006).unwrap(), X6);
}
