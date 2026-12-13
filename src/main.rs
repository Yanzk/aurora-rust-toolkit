use aurora_toolkit_core::map::bit_map::BitMap;

fn main() {
    println!("Hello, world!");
    bit_map();
}

fn bit_map() {
    let mut bit_map = BitMap::try_new(129).unwrap();
    bit_map
        .set(0)
        .unwrap_or_else(|e| println!("Failed to set bits :{}", e));

    if let Err(err) = bit_map.set(63) {
        panic!("Failed to set bits :{}", err);
    }
    if let Err(err) = bit_map.set(bit_map.len() - 1) {
        panic!("Failed to set bits :{}", err);
    }
    let y = bit_map.get(0).unwrap();
    println!("{}", y);
    println!("{:?}", bit_map);

    match bit_map.print_binary() {
        Ok(output) => println!("{}", output),
        Err(e) => println!("{}", e),
    }
}
