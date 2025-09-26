
use embedded_hal::{
    delay::DelayNs,
    digital::{InputPin,OutputPin},
};

use crate::DhtError;

#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Dht22<PIN, D> {
    pin: PIN,
    delay: D,
}
#[derive(Clone,Copy,Debug,PartialEq)]

pub struct Reading {
    pub temperature: f32,
    pub relative_humidity: f32,
}

const TIMEOUT_US: u8 = 100;

impl<PIN, DELAY, E> Dht22<PIN,DELAY>
where
    PIN: InputPin<Error = E> + OutputPin<Error = E>,
    DELAY: DelayNs,
{
    pub fn new(pin: PIN,delay:DELAY) -> Self {
        Dht22 {pin, delay }
    }

    fn wait_for_state<F>(delay: &mut DELAY, mut condition: F) -> Result<(),DhtError<E>>
    where
        F: FnMut() -> Result<bool, E>,
    {
        for _ in 0..TIMEOUT_US {
            if condition()? {
                return Ok(());
        }
        delay.delay_us(1);
    }
    Err(DhtError::Timeout)
    } 

    fn wait_for_high(&mut self) -> Result<(), DhtError<E>> {
        Self::wait_for_state(&mut self.delay, || self.pin.is_high())
    }

    fn wait_for_low(&mut self) -> Result<(), DhtError<E>> {
        Self::wait_for_state(&mut self.delay, || self.pin.is_low())
    }

    fn start(&mut self) -> Result<(), DhtError<E>> {
        self.pin.set_low()?;
        self.delay.delay_ms(1);
        self.pin.set_high()?;
        self.delay.delay_us(40);

        self.wait_for_low()?;
        self.wait_for_high()?;
        Ok(())
    }

    fn read_bit(&mut self) -> Result<bool,DhtError<E>> {
        self.wait_for_low()?;
        self.wait_for_high()?;
        
        self.delay.delay_us(35);
        let bit_is_one = self.pin.is_high()?;
        self.wait_for_low()?;

        Ok(bit_is_one)
    }

    fn read_byte(&mut self) -> Result<u8 , DhtError<E>> {
        let mut byte: u8 = 0;

        for i in 0..8 {
            let bit_mask = 1 << (7-i) ;
            if self.read_bit()?{
                byte |= bit_mask;
            }
        }
        Ok(byte)
    }

    fn parse_data(&self,data: [u8; 4]) -> Reading {
        let [hum_hi, hum_lo , temp_hi , temp_lo] = data ;
        let joined_humidity = u16::from_be_bytes([hum_hi,hum_lo]);
        let relative_humidity = joined_humidity as f32 / 10.0 ;

        let is_temp_negative = (temp_hi >> 7) !=0 ;
        let temp_hi = temp_hi & 0b0111_1111;

        let joined_temp = u16::from_be_bytes([temp_hi,temp_lo]);
        let mut temperature = joined_temp as f32 / 10.0 ;
        if is_temp_negative {
            temperature = -temperature ;
        }
        Reading { temperature , 
            relative_humidity ,
        }
    }

    pub fn read(&mut self) -> Result <Reading,DhtError<E>> {
        self.start()?;
        let mut data = [0; 4];
        for b in data.iter_mut(){
            *b = self.read_byte()?;
        }

        let checksum = self.read_byte()? ;
        if data.iter().fold(0u8, |sum, v| sum.wrapping_add(*v)) != checksum {
            Err(DhtError::ChecksumMismatch)
        }else {
            Ok(self.parse_data(data))
        }
    }
}




#[cfg(test)]
mod tests{
    use super::* ;
    use embedded_hal::delay;
    use embedded_hal_mock::eh1::delay::CheckedDelay;
    use embedded_hal_mock::eh1::delay::NoopDelay;
    use embedded_hal_mock::eh1::delay::Transaction as DelayTx;
    use embedded_hal_mock::eh1::digital::{
        Mock as PinMock, State as PinState, Transaction as PinTx,
    };
    
    #[test]
    fn test_wait_for_state() {
        let mut expect = vec![];
        expect.extend_from_slice(&[
            PinTx::set(PinState::High),
            PinTx::get(PinState::Low),
            PinTx::get(PinState::Low),

            PinTx::get(PinState::High),
            PinTx::get(PinState::Low),
        ]);
        let mut pin = PinMock::new(&expect);
        pin.set_high().unwrap();

        let delay_transaction = vec![DelayTx::delay_us(1),DelayTx::delay_us(1)] ;
        let mut delay = CheckedDelay::new(&delay_transaction);

        let mut dht = Dht22::new(pin.clone(),&mut delay);
        dht.wait_for_high().unwrap();
        dht.wait_for_low().unwrap();

        pin.done() ;
        delay.done() ;
    }

    fn start_sequence() -> Vec<PinTx> {
        vec![
            PinTx::set(PinState::Low),
            PinTx::set(PinState::High),
            PinTx::get(PinState::Low),
            PinTx::get(PinState::High),
        ]
    }

    #[test]
    fn test_start_sequence(){
        let mut expect = vec![] ;
        expect.extend_from_slice(&start_sequence());
        let mut pin = PinMock::new(&expect);

        let delay_transactions = vec![DelayTx::delay_ms(1),DelayTx::delay_us(40)];
        let mut delay = CheckedDelay::new(&delay_transactions);

        let mut dht = Dht22::new(pin.clone(), &mut delay);
        dht.start().unwrap();

        pin.done();
        delay.done();            
        
    }

    #[test]
    fn test_read_bit_one(){
        let mut pin = PinMock::new(&[
            PinTx::get(PinState::Low),
            PinTx::get(PinState::High),
            PinTx::get(PinState::High),
            PinTx::get(PinState::Low),
        ]);
        let delay_transactions = vec![
            DelayTx::delay_us(35),
        ];

        let mut delay = CheckedDelay::new(&delay_transactions);
        let mut dht = Dht22::new(pin.clone(),&mut delay);

        let bit = dht.read_bit().unwrap();
        assert!(bit);

        pin.done();
        delay.done();
    }

    #[test]
    fn test_read_bit_zero() {
        let mut pin = PinMock::new(&[
            PinTx::get(PinState::High),
            PinTx::get(PinState::Low),

            PinTx::get(PinState::Low),
            PinTx::get(PinState::High),

            PinTx::get(PinState::Low),//bit is low after waiting 35us 

            PinTx::get(PinState::High),
            PinTx::get(PinState::Low),

        ]);

        let delay_transactions = vec![
            DelayTx::delay_us(1),
            DelayTx::delay_us(1),
            DelayTx::delay_us(35),
            DelayTx::delay_us(1),
        ];

        let mut delay = CheckedDelay::new(&delay_transactions);
        let mut dht = Dht22::new(pin.clone(),&mut delay);
        let bit = dht.read_bit().unwrap() ;
        assert!(!bit);

        pin.done();
        delay.done();
    }

    #[test]
    fn test_read_timeout(){
        let pin_expects: Vec<PinTx> = (0..100).map(|_| PinTx::get(PinState::High)).collect();
         let mut pin = PinMock::new(&pin_expects);

         let mut delay_expects: Vec<DelayTx> = (0..100).map(|_| DelayTx::delay_ns(1)).collect(); 

         let mut delay = CheckedDelay::new(&delay_expects);

         let mut dht = Dht22::new(pin.clone(),&mut delay) ;

         assert_eq!(dht.read_bit().unwrap_err(),DhtError::Timeout) ;

         pin.done();
         delay.done(); 
    }

    fn encode_byte(byte: u8) -> Vec<PinTx> {
        (0..8)
            .flat_map(|i| {
                let bit = (byte >> (7-i)) & 1 ;
                vec![
                    PinTx::get(PinState::Low),
                    PinTx::get(PinState::High),
                    PinTx::get(if bit == 1 {
                        PinState::High
                    }else {
                        PinState::Low 
                    }),
                    PinTx::get(PinState::Low),

                ]
            }).collect() 
    }

    #[test]
    fn test_read_byte() {
        let pin_states = encode_byte(0b10111010);
        let mut pin = PinMock::new(&pin_states);
        let delay_expects = vec![DelayTx::delay_us(35); 8];
        let mut delay = CheckedDelay::new(&delay_expects);
        
        let mut dht = Dht22::new(pin.clone(),&mut delay);
        let byte = dht.read_byte().unwrap();
        assert_eq!(byte,0b10111010);

        pin.done();
        delay.done();
    }

    #[test]
    fn test_parse_data_positive_temp() {
        let mut pin = PinMock::new(&[]);
        let dht = Dht22::new(pin.clone(),NoopDelay);
        let data = [0x02,0x02B,0x00,0xF6];
        let reading = dht.parse_data(data);

        assert_eq!(
            reading,
            Reading{
                relative_humidity: 55.5,
                temperature: 24.6,
            }
        );
        pin.done();
    }

    #[test]
    fn test_parse_data_negative_temp() {
        let mut pin = PinMock::new(&[]);
        let dht = Dht22::new(pin.clone(), NoopDelay);

        let data = [0x01,0x90,0x80,0x0A];
        let reading = dht.parse_data(data) ;

        assert_eq!(
            reading,
            Reading{
                relative_humidity: 40.0,
                temperature: -1.0,
            }
        );
        pin.done();
    }

    #[test]
    fn test_read_valid(){
        let mut pin_states = start_sequence();

        let data_bytes = [0x01,0x90,0x00,0xF6];
        let checksum = 0x87 ;

        for byte in data_bytes.iter().chain(std::iter::once(&checksum)){
            pin_states.extend(encode_byte(*byte));
        }

        let mut pin = PinMock::new(&pin_states);

        let mut delay_transactions = vec![DelayTx::delay_ms(1),DelayTx::delay_us(40)];

        delay_transactions.extend(std::iter::repeat(DelayTx::delay_us(35)).take(40)); 

        let mut delay = CheckedDelay::new(&delay_transactions);

        let mut dht = Dht22::new(pin.clone(),&mut delay) ;
        let reading = dht.read().unwrap();

        assert_eq!(
            reading,
            Reading {
                relative_humidity: 40.0,
                temperature: 24.6,
        }
    );
        pin.done();
        delay.done();
    }

    #[test]
fn test_read_invalid() {
    let mut pin_states = start_sequence();

    let data_bytes = [0x01, 0x90, 0x00, 0xF6];
    let checksum = 0x81; // Wrong checksum value

    for byte in data_bytes.iter().chain(std::iter::once(&checksum)) {
        pin_states.extend(encode_byte(*byte));
    }

    let mut pin = PinMock::new(&pin_states);
    let mut delay_transactions = vec![DelayTx::delay_ms(1), DelayTx::delay_us(40)];
    delay_transactions.extend(std::iter::repeat(DelayTx::delay_us(35)).take(40));

    let mut delay = CheckedDelay::new(&delay_transactions);

    let mut dht = Dht22::new(pin.clone(), &mut delay);
    assert_eq!(dht.read().unwrap_err(), DhtError::ChecksumMismatch);

    pin.done();
    delay.done();
}
    

}

