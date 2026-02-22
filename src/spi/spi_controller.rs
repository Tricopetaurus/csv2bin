use std::fs;
use std::io;
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;
use crate::spi::spi_event::SpiEvent;

const EVENT_TIMEOUT: f64 =  0.0001;

// Be suspicious of any offset claiming to be > 32 MB.
const MAX_OFFSET: u64 = 32 * 1024 * 1024;

#[derive(Debug)]
pub enum SpiControllerError {
    UnsupportedOpcode,
    AddressTooBig,
    FsError,
}

#[derive(Debug)]
enum State {
    ParseOp,
    Op3ReadAddr1, // 24-16
    Op3ReadAddr2, // 15-8
    Op3ReadAddr3, // 7-0
    Op3ReadData,
    OpPrintScratch,
}

pub struct SpiController{
    state: State,
    last_event: SpiEvent,
    byte_buf: Vec<u8>,
    read_addr: u32,
    bin_path: String,
}

impl SpiController {
    pub fn new(s: &str) -> SpiController {
       SpiController {
           state: State::ParseOp,
           last_event: SpiEvent::null(),
           byte_buf: Vec::new(),
           read_addr: 0,
           bin_path: String::from(s),
       }
    }

    pub fn reset(&mut self) {
        self.state = State::ParseOp;
        self.byte_buf = Vec::new();
        self.last_event = SpiEvent::null();
        self.read_addr = 0;
    }

    fn open_file(&mut self) -> Result<fs::File, io::Error> {
        let path = Path::new(&self.bin_path);
        if !path.exists() {
            let f = fs::File::create(&path)?;
            Ok(f)
        } else {
            let f = fs::OpenOptions::new().read(true).write(true).open(&self.bin_path)?;
            Ok(f)
        }
    }

    fn write_bytes(&mut self) -> Result<(), SpiControllerError> {
        let mut f = self.open_file().map_err(|_| SpiControllerError::FsError)?;
        // Head off to where we need to dump these bytes
        f.seek(SeekFrom::Start(self.read_addr as u64)).map_err(|_| SpiControllerError::FsError)?;
        // Now dump the bytes
        f.write_all(&self.byte_buf).map_err(|_| SpiControllerError::FsError)?;
        Ok(())
    }

    fn op_to_str(op: u8) -> &'static str {
        match op {
            0x03 => "Read Bytes",
            0x9F => "Get JEDEC ID",
            0x05 => "Get Status",
            0x06 => "Write Enable",
            0x02 => "Write Bytes",
            _ => "???"
        }
    }

    fn generic_print_op(op: u8) -> bool {
        match op {
            0x9F => true,
            0x05 => true,
            _ => false
        }
    }

    pub fn consume(&mut self, event: SpiEvent) -> Result<(), SpiControllerError> {
        // println!("State: {:?}", self.state);
        // println!("Consuming event {:?}", event );
        match self.state {
            State::ParseOp => {
                let new_op = event.mosi_b;
                println!("Processing Command {}", Self::op_to_str(new_op));
                // Pretend writing is the same as reading I guess...
                // TODO: Put together better printing abt this
                if new_op == 0x03 || new_op == 0x02 {
                    self.state = State::Op3ReadAddr1;
                    Ok(())
                } else if new_op == 0x06 {
                    // Write Enable
                    Ok(())
                }
                else if Self::generic_print_op(new_op) {
                    self.last_event = event;
                    self.state = State::OpPrintScratch;
                    Ok(())
                }
                else {
                    eprintln!("Unsupported opcode 0x{:02x}", new_op);
                    Err(SpiControllerError::UnsupportedOpcode)
                }
            },

            State::Op3ReadAddr1 => {
                let addr_offset = (event.miso_b as u32) << 8*2;
                self.read_addr += addr_offset;
                self.state = State::Op3ReadAddr2;
                Ok(())
            },
            State::Op3ReadAddr2 => {
                let addr_offset = (event.miso_b as u32) << 8*1;
                self.read_addr += addr_offset;
                self.state = State::Op3ReadAddr3;
                Ok(())
            },
            State::Op3ReadAddr3 => {
                let addr_offset = event.miso_b as u32;
                self.read_addr += addr_offset;
                self.state = State::Op3ReadData;
                self.last_event = event;

                if self.read_addr as u64 > MAX_OFFSET {
                    Err(SpiControllerError::AddressTooBig)
                } else {
                    Ok(())
                }
            },

            State::Op3ReadData => {
                // Check the time delta between this event and the last one.
                // Once we've had enough of a break to imply CS delta, push bytes.
                let time_delta = event.time_s - self.last_event.time_s;
                if time_delta.abs() > EVENT_TIMEOUT {
                // if event.mosi_b != 0x00 {
                    self.write_bytes()?;
                    // Cheating here; we still need to consume this event.
                    self.reset();
                    return self.consume(event);
                } else {
                    self.byte_buf.push(event.miso_b);
                    self.last_event = event;
                    Ok(())
                }
            }

            State::OpPrintScratch => {
                // Just ... Print out the bytes until we see a new command
                // let time_delta = event.time_s - self.last_event.time_s;
                if event.mosi_b != 0x00 {
                    println!("{:?}", self.byte_buf);
                    self.reset();
                    return self.consume(event);
                } else {
                    self.byte_buf.push(event.miso_b);
                    self.last_event = event;
                    Ok(())
                }
            }
        }
    }
}