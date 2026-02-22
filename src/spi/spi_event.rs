#[derive(Debug)]
pub enum SpiError {
    WrongNumCols,
    CannotParseTime,
    CannotParseByte,
}

#[derive(Debug)]
pub struct SpiEvent {
    pub time_s: f64,
    pub mosi_b: u8,
    pub miso_b: u8,
}

impl SpiEvent {
    fn from_hex_str(s: &str) -> Result<u8, SpiError> {
        if s.starts_with("0x") || s.starts_with("0X") {
            if s.len() >= 4 && (s.len() % 2 == 0) {
                let result = u64::from_str_radix(&s[2..], 16);
                if let Ok(result) = result {
                    if result <= u8::MAX as u64 {
                        return Ok(result as u8);
                    }
                } else {
                    return Err(SpiError::CannotParseTime);
                }
            }
        }
        return Err(SpiError::CannotParseByte);
    }

    pub fn null() -> SpiEvent {
        SpiEvent {
            time_s: 0.0,
            mosi_b: 0,
            miso_b: 0,
        }
    }

    pub fn from_str(s: &str) -> Result<SpiEvent, SpiError> {
        // Start by splitting the given string, should be our args
        let args: Vec<&str> = s.split(",").collect();
        if args.len() != 4 {
            return Err(SpiError::WrongNumCols);
        }

        let time_s: f64 = args[0].parse().map_err(|_| SpiError::CannotParseTime)?;
        let mosi_b = Self::from_hex_str(args[2])?;
        let miso_b = Self::from_hex_str(args[3])?;
        return Ok(SpiEvent {
            time_s,
            mosi_b,
            miso_b,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn good_line_parse() {
        let inputs = ["12.424124925999999,0,0x03,0xFF", "12.424124925999999,0,0x0003,0x00FF"];
        let _ = inputs.into_iter().map(|input| {
            let result = SpiEvent::from_str(input);
            assert!(result.is_ok(), "{:?}", result);
            let event = result.unwrap();
            assert_eq!(event.time_s, 12.424124925999999);
            assert_eq!(event.mosi_b, 0x03);
            assert_eq!(event.miso_b, 0xFF);
        });
    }

    #[test]
    fn byte_too_big() {
        let input = "12.424124925999999,0,0x0300,0xFF00";
        let result = SpiEvent::from_str(input);
        assert!(matches!(result, Err(SpiError::CannotParseByte)));
    }
}
