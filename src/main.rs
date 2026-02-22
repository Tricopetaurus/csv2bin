mod spi;

use std::env;
use spi::spi_controller::SpiController;
use std::path::Path;
use std::io::{self, BufRead};
use std::fs::File;
use crate::spi::spi_event::SpiEvent;

fn print_usage() {
    println!("{} - Convert a CSV from reading a 25-series flash chip to a binary file.", env!("CARGO_PKG_NAME"));
    println!("  Usage: {} in.csv out.bin", env!("CARGO_PKG_NAME"));
}

// The output is wrapped in a Result to allow matching on errors.
// Returns an Iterator to the Reader of the lines of the file.
fn read_lines<P>(filename: P) -> io::Result<io::Lines<io::BufReader<File>>>
where P: AsRef<Path>, {
    let file = File::open(filename)?;
    Ok(io::BufReader::new(file).lines())
}
fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 3 {
        print_usage();
        return;
    }

    let in_file = &args[1];
    let out_file = &args[2];

    let path = Path::new(&in_file);
    if !path.exists() {
        eprintln!("{} does not exist!", in_file);
        return;
    }

    let mut lines = read_lines(in_file).unwrap();
    // Skip the first line, it's just header info
    lines.next();
    let mut controller = SpiController::new(out_file);
    for line in lines.map_while(Result::ok) {
        let event = SpiEvent::from_str(&line).unwrap();
        controller.consume(event).unwrap();
    }
}
