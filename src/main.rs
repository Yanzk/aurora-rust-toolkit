use aurora_toolkit_core::map::bit_map::BitMap;

fn main() {
    println!("Hello, world!");
    let mut x = BitMap::try_new(23).unwrap();
    x.set(0)
        .unwrap_or_else(|e| panic!("Failed to set bits :{}", e));

    let y = x.get(0).unwrap();
    println!("{}", y);
}
