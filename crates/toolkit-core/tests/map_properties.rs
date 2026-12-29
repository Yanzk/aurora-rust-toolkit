//! 位图模块的边界与模型对照测试。

use aurora_toolkit_core::map::bit_map::BitMap;

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        let mut value = self.0;
        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        self.0 = value;
        value
    }

    fn range(&mut self, start: usize, end: usize) -> usize {
        assert!(start <= end);
        start + (self.next() as usize) % (end - start + 1)
    }
}

#[test]
fn bitmap_matches_vec_model_for_arbitrary_operations() {
    let mut rng = Rng::new(0x8EBC_6F4A_7C15_F39A);
    for length in [1usize, 2, 7, 63, 64, 65, 127, 128, 129, 257] {
        let mut bitmap = BitMap::try_new(length).unwrap();
        let mut model = vec![false; length];

        for _ in 0..2000 {
            let index = rng.range(0, length - 1);
            match rng.range(0, 4) {
                0 => {
                    bitmap.set(index).unwrap();
                    model[index] = true;
                }
                1 => {
                    bitmap.clear(index).unwrap();
                    model[index] = false;
                }
                2 => {
                    bitmap.flip(index).unwrap();
                    model[index] = !model[index];
                }
                3 => {
                    bitmap.set_value(index, true).unwrap();
                    model[index] = true;
                }
                _ => {
                    bitmap.set_value(index, false).unwrap();
                    model[index] = false;
                }
            }
            assert_eq!(bitmap.get(index).unwrap(), model[index]);
        }

        assert_eq!(bitmap.len(), length);
        assert!(!bitmap.is_empty());
        assert!(bitmap.capacity() >= length);
        assert_eq!(
            bitmap.cardinality(),
            model.iter().filter(|value| **value).count()
        );
        assert_eq!(bitmap.is_all_clear(), model.iter().all(|value| !*value));

        for (index, expected) in model.iter().enumerate() {
            assert_eq!(bitmap.get(index).unwrap(), *expected);
        }

        for start in 0..length {
            assert_eq!(
                bitmap.next_set_bit(start).unwrap(),
                (start..length).find(|&index| model[index])
            );
            assert_eq!(
                bitmap.next_clear_bit(start).unwrap(),
                (start..length).find(|&index| !model[index])
            );
        }
        for end in 0..=length {
            assert_eq!(
                bitmap.previous_set_bit(end).unwrap(),
                (0..end).rev().find(|&index| model[index])
            );
            assert_eq!(
                bitmap.previous_clear_bit(end).unwrap(),
                (0..end).rev().find(|&index| !model[index])
            );
        }

        assert!(bitmap.get(length).is_err());
        assert!(bitmap.next_set_bit(length).is_err());
        assert!(bitmap.next_clear_bit(length).is_err());
        assert!(bitmap.previous_set_bit(length + 1).is_err());
        assert!(bitmap.previous_clear_bit(length + 1).is_err());
    }
}

#[test]
fn bitmap_single_bit_and_bulk_boundaries() {
    assert!(BitMap::try_new(0).is_err());

    let mut bitmap = BitMap::try_new(1).unwrap();
    assert_eq!(bitmap.len(), 1);
    assert_eq!(bitmap.capacity(), 64);
    assert_eq!(bitmap.next_set_bit(0).unwrap(), None);
    assert_eq!(bitmap.next_clear_bit(0).unwrap(), Some(0));
    bitmap.set(0).unwrap();
    assert!(bitmap.get(0).unwrap());
    assert_eq!(bitmap.cardinality(), 1);
    assert_eq!(bitmap.next_set_bit(0).unwrap(), Some(0));
    assert_eq!(bitmap.next_clear_bit(0).unwrap(), None);
    assert_eq!(bitmap.previous_set_bit(1).unwrap(), Some(0));
    assert_eq!(bitmap.previous_clear_bit(1).unwrap(), None);

    for length in [1usize, 63, 64, 65, 129] {
        let mut bitmap = BitMap::try_new(length).unwrap();
        bitmap.set_all();
        assert_eq!(bitmap.cardinality(), length);
        assert!(!bitmap.is_all_clear());
        for index in 0..length {
            assert!(bitmap.get(index).unwrap());
        }
        bitmap.clear_all();
        assert_eq!(bitmap.cardinality(), 0);
        assert!(bitmap.is_all_clear());
        for index in 0..length {
            assert!(!bitmap.get(index).unwrap());
        }
    }
}
