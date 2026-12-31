#[cfg(test)]
mod tests {
    use crate::map::bit_map::{BitMap, BitMapError};
    use std::time::Instant;

    /// 验证位图错误实现标准错误 trait，并可读地描述失败原因。
    #[test]
    fn test_error_trait() {
        fn assert_error<T: std::error::Error + Send + Sync + 'static>() {}
        assert_error::<BitMapError>();

        assert_eq!(
            BitMap::try_new(0).unwrap_err().to_string(),
            "InvalidArgument: Bitmap size cannot be 0"
        );
        let bm = BitMap::try_new(1).unwrap();
        let err = bm.get(1).unwrap_err();
        assert_eq!(err.to_string(), "OutOfBounds: Index out of bounds 1");
        assert!(matches!(err, BitMapError::OutOfBounds(1)));
    }

    // ========== try_new ==========

    #[test]
    fn test_new_zero_length() {
        let result = BitMap::try_new(0);
        assert!(result.is_err());
    }

    #[test]
    fn test_new_normal() {
        let bm = BitMap::try_new(64).unwrap();
        assert_eq!(bm.len(), 64);
        assert_eq!(bm.capacity(), 64);
    }

    #[test]
    fn test_new_non_multiple() {
        let bm = BitMap::try_new(70).unwrap();
        assert_eq!(bm.len(), 70);
        assert_eq!(bm.capacity(), 128);
    }

    // ========== set / clear / get ==========

    #[test]
    fn test_set_and_get() {
        let mut bm = BitMap::try_new(64).unwrap();
        bm.set(5).unwrap();
        assert!(bm.get(5).unwrap());
        assert!(!bm.get(0).unwrap());
        assert!(!bm.get(63).unwrap());
    }

    #[test]
    fn test_clear() {
        let mut bm = BitMap::try_new(64).unwrap();
        bm.set(5).unwrap();
        assert!(bm.get(5).unwrap());
        bm.clear(5).unwrap();
        assert!(!bm.get(5).unwrap());
    }

    #[test]
    fn test_flip() {
        let mut bm = BitMap::try_new(64).unwrap();
        bm.flip(5).unwrap();
        assert!(bm.get(5).unwrap());
        bm.flip(5).unwrap();
        assert!(!bm.get(5).unwrap());
    }

    #[test]
    fn test_set_out_of_bounds() {
        let mut bm = BitMap::try_new(64).unwrap();
        assert!(bm.set(64).is_err());
        assert!(bm.set(100).is_err());
    }

    #[test]
    fn test_get_out_of_bounds() {
        let bm = BitMap::try_new(64).unwrap();
        assert!(bm.get(64).is_err());
    }

    // ========== set_all / clear_all ==========

    #[test]
    fn test_set_all_exact_multiple() {
        let mut bm = BitMap::try_new(64).unwrap();
        bm.set_all();
        assert_eq!(bm.cardinality(), 64);
        assert!(!bm.is_all_clear());
    }

    #[test]
    fn test_set_all_non_multiple() {
        let mut bm = BitMap::try_new(70).unwrap();
        bm.set_all();
        // 只有 70 位有效，尾巴位（bit 70~127）应该是 0
        assert_eq!(bm.cardinality(), 70);
        assert!(bm.get(69).unwrap());
        // bit 70 是尾巴位，不属于 length，set_all 不应该设置它
        // 但 get(70) 会报 OutOfBounds，因为 >= length
        assert!(bm.get(70).is_err());
    }

    #[test]
    fn test_set_all_length_1() {
        let mut bm = BitMap::try_new(1).unwrap();
        bm.set_all();
        assert_eq!(bm.cardinality(), 1);
        assert!(bm.get(0).unwrap());
    }

    #[test]
    fn test_clear_all() {
        let mut bm = BitMap::try_new(64).unwrap();
        bm.set_all();
        bm.clear_all();
        assert_eq!(bm.cardinality(), 0);
        assert!(bm.is_all_clear());
    }

    // ========== cardinality ==========

    #[test]
    fn test_cardinality() {
        let mut bm = BitMap::try_new(128).unwrap();
        bm.set(0).unwrap();
        bm.set(63).unwrap();
        bm.set(64).unwrap();
        bm.set(127).unwrap();
        assert_eq!(bm.cardinality(), 4);
    }

    // ========== next_set_bit ==========

    #[test]
    fn test_next_set_bit_basic() {
        let mut bm = BitMap::try_new(64).unwrap();
        bm.set(5).unwrap();
        bm.set(10).unwrap();
        assert_eq!(bm.next_set_bit(0).unwrap(), Some(5));
        assert_eq!(bm.next_set_bit(5).unwrap(), Some(5));
        assert_eq!(bm.next_set_bit(6).unwrap(), Some(10));
        assert_eq!(bm.next_set_bit(11).unwrap(), None);
    }

    #[test]
    fn test_next_set_bit_out_of_bounds() {
        let bm = BitMap::try_new(64).unwrap();
        assert!(bm.next_set_bit(64).is_err());
    }

    #[test]
    fn test_next_set_bit_cross_row() {
        let mut bm = BitMap::try_new(128).unwrap();
        bm.set(5).unwrap();
        bm.set(70).unwrap();
        assert_eq!(bm.next_set_bit(6).unwrap(), Some(70));
        assert_eq!(bm.next_set_bit(70).unwrap(), Some(70));
        assert_eq!(bm.next_set_bit(71).unwrap(), None);
    }

    #[test]
    fn test_next_set_bit_length_1() {
        let mut bm = BitMap::try_new(1).unwrap();
        bm.set(0).unwrap();
        assert_eq!(bm.next_set_bit(0).unwrap(), Some(0));
    }

    // ========== next_clear_bit ==========

    #[test]
    fn test_next_clear_bit_basic() {
        let mut bm = BitMap::try_new(64).unwrap();
        bm.set(5).unwrap();
        bm.set(10).unwrap();
        assert_eq!(bm.next_clear_bit(0).unwrap(), Some(0));
        assert_eq!(bm.next_clear_bit(5).unwrap(), Some(6)); // bit 5 是 1，从 5 开始找，下一个 0 是 6
        assert_eq!(bm.next_clear_bit(11).unwrap(), Some(11));
    }

    #[test]
    fn test_next_clear_bit_all_set() {
        let mut bm = BitMap::try_new(64).unwrap();
        bm.set_all();
        assert_eq!(bm.next_clear_bit(0).unwrap(), None);
    }

    #[test]
    fn test_next_clear_bit_non_multiple_length() {
        let mut bm = BitMap::try_new(70).unwrap();
        bm.set_all();
        // 70 位全 1，尾巴位不属于 BitMap，next_clear_bit 不应该返回 >= 70 的位
        assert_eq!(bm.next_clear_bit(0).unwrap(), None);
    }

    #[test]
    fn test_next_clear_bit_length_1() {
        let mut bm = BitMap::try_new(1).unwrap();
        // bit 0 默认是 0
        assert_eq!(bm.next_clear_bit(0).unwrap(), Some(0));
        bm.set(0).unwrap();
        assert_eq!(bm.next_clear_bit(0).unwrap(), None);
    }

    #[test]
    fn test_next_clear_bit_cross_row() {
        let mut bm = BitMap::try_new(128).unwrap();
        bm.set_all();
        bm.clear(70).unwrap();
        assert_eq!(bm.next_clear_bit(0).unwrap(), Some(70));
    }

    // ========== previous_set_bit ==========

    #[test]
    fn test_previous_set_bit_basic() {
        let mut bm = BitMap::try_new(64).unwrap();
        bm.set(5).unwrap();
        bm.set(10).unwrap();
        assert_eq!(bm.previous_set_bit(11).unwrap(), Some(10));
        assert_eq!(bm.previous_set_bit(10).unwrap(), Some(5));
        assert_eq!(bm.previous_set_bit(5).unwrap(), None);
        assert_eq!(bm.previous_set_bit(0).unwrap(), None);
    }

    #[test]
    fn test_previous_set_bit_at_length() {
        let mut bm = BitMap::try_new(64).unwrap();
        bm.set(5).unwrap();
        bm.set(63).unwrap();
        assert_eq!(bm.previous_set_bit(64).unwrap(), Some(63));
        assert_eq!(bm.previous_set_bit(6).unwrap(), Some(5));
    }

    #[test]
    fn test_previous_set_bit_zero() {
        let bm = BitMap::try_new(64).unwrap();
        assert_eq!(bm.previous_set_bit(0).unwrap(), None);
    }

    #[test]
    fn test_previous_set_bit_out_of_bounds() {
        let bm = BitMap::try_new(64).unwrap();
        assert!(bm.previous_set_bit(65).is_err());
    }

    #[test]
    fn test_previous_set_bit_cross_row() {
        let mut bm = BitMap::try_new(128).unwrap();
        bm.set(5).unwrap();
        bm.set(70).unwrap();
        assert_eq!(bm.previous_set_bit(128).unwrap(), Some(70));
        assert_eq!(bm.previous_set_bit(70).unwrap(), Some(5));
        assert_eq!(bm.previous_set_bit(5).unwrap(), None);
    }

    // ========== previous_clear_bit ==========

    #[test]
    fn test_previous_clear_bit_basic() {
        let mut bm = BitMap::try_new(64).unwrap();
        bm.set_all();
        bm.clear(5).unwrap();
        bm.clear(10).unwrap();
        assert_eq!(bm.previous_clear_bit(11).unwrap(), Some(10));
        assert_eq!(bm.previous_clear_bit(10).unwrap(), Some(5));
        assert_eq!(bm.previous_clear_bit(5).unwrap(), None);
        assert_eq!(bm.previous_clear_bit(0).unwrap(), None);
    }

    #[test]
    fn test_previous_clear_bit_at_length() {
        let mut bm = BitMap::try_new(64).unwrap();
        bm.set_all();
        bm.clear(63).unwrap();
        assert_eq!(bm.previous_clear_bit(64).unwrap(), Some(63));
    }

    #[test]
    fn test_previous_clear_bit_zero() {
        let bm = BitMap::try_new(64).unwrap();
        assert_eq!(bm.previous_clear_bit(0).unwrap(), None);
    }

    #[test]
    fn test_previous_clear_bit_out_of_bounds() {
        let bm = BitMap::try_new(64).unwrap();
        assert!(bm.previous_clear_bit(65).is_err());
    }

    #[test]
    fn test_previous_clear_bit_all_set() {
        let mut bm = BitMap::try_new(64).unwrap();
        bm.set_all();
        assert_eq!(bm.previous_clear_bit(64).unwrap(), None);
    }

    #[test]
    fn test_previous_clear_bit_length_1() {
        let mut bm = BitMap::try_new(1).unwrap();
        // bit 0 默认是 0
        assert_eq!(bm.previous_clear_bit(1).unwrap(), Some(0));
        bm.set(0).unwrap();
        assert_eq!(bm.previous_clear_bit(1).unwrap(), None);
    }

    // ========== iter ==========

    #[test]
    fn test_iter_matches_get() {
        let mut bm = BitMap::try_new(70).unwrap();
        for index in [0, 5, 63, 64, 69] {
            bm.set(index).unwrap();
        }

        for (i, x) in bm.iter().enumerate() {
            println!("index: {} {}", i, x);
        }
        let bits: Vec<bool> = bm.iter().collect();
        let expected: Vec<bool> = (0..bm.len()).map(|index| bm.get(index).unwrap()).collect();
        assert_eq!(bits, expected);
        assert_eq!(bits.iter().filter(|&&bit| bit).count(), 5);
    }

    #[test]
    fn test_iter_boundaries_and_tail_bits() {
        for len in [1, 63, 64, 65, 70] {
            let mut bm = BitMap::try_new(len).unwrap();
            let all_zero: Vec<bool> = bm.iter().collect();
            assert_eq!(all_zero, vec![false; len]);

            bm.set_all();
            let all_one: Vec<bool> = bm.iter().collect();
            assert_eq!(all_one, vec![true; len]);
        }
    }

    #[test]
    fn test_iter_size_hint_and_fused() {
        let mut bm = BitMap::try_new(70).unwrap();
        bm.set(69).unwrap();
        let mut iter = bm.iter();

        assert_eq!(iter.size_hint(), (70, Some(70)));
        assert_eq!(iter.len(), 70);
        assert_eq!(iter.next(), Some(false));
        assert_eq!(iter.len(), 69);

        assert_eq!(iter.by_ref().count(), 69);
        assert_eq!(iter.next(), None);
        assert_eq!(iter.next(), None);
        assert_eq!(iter.size_hint(), (0, Some(0)));
    }

    // ========== iter_set_bits / iter_clear_bits ==========

    #[test]
    fn test_iter_set_bits_and_clear_bits_match_get() {
        let mut bm = BitMap::try_new(70).unwrap();
        for index in [0, 5, 63, 64, 69] {
            bm.set(index).unwrap();
        }

        let set_bits: Vec<usize> = bm.iter_set_bits().collect();
        assert_eq!(set_bits, vec![0, 5, 63, 64, 69]);

        let clear_bits: Vec<usize> = bm.iter_clear_bits().collect();
        let expected_clear_bits: Vec<usize> = (0..bm.len())
            .filter(|&index| !bm.get(index).unwrap())
            .collect();
        assert_eq!(clear_bits, expected_clear_bits);
    }

    #[test]
    fn test_iter_set_bits_and_clear_bits_boundaries() {
        for len in [1, 63, 64, 65, 70] {
            let mut bm = BitMap::try_new(len).unwrap();
            assert_eq!(bm.iter_set_bits().collect::<Vec<_>>(), Vec::<usize>::new());
            assert_eq!(
                bm.iter_clear_bits().collect::<Vec<_>>(),
                (0..len).collect::<Vec<_>>()
            );

            bm.set_all();
            assert_eq!(
                bm.iter_set_bits().collect::<Vec<_>>(),
                (0..len).collect::<Vec<_>>()
            );
            assert_eq!(
                bm.iter_clear_bits().collect::<Vec<_>>(),
                Vec::<usize>::new()
            );
        }
    }

    #[test]
    fn test_iter_set_bits_and_clear_bits_size_hint_fused() {
        let mut bm = BitMap::try_new(70).unwrap();
        bm.set(5).unwrap();
        bm.set(69).unwrap();

        let mut set_bits = bm.iter_set_bits();
        assert_eq!(set_bits.size_hint(), (0, Some(70)));
        assert_eq!(set_bits.next(), Some(5));
        assert_eq!(set_bits.size_hint(), (0, Some(64)));
        assert_eq!(set_bits.next(), Some(69));
        assert_eq!(set_bits.next(), None);
        assert_eq!(set_bits.next(), None);

        let mut clear_bits = bm.iter_clear_bits();
        assert_eq!(clear_bits.next(), Some(0));
        assert_eq!(clear_bits.next(), Some(1));
        assert_eq!(clear_bits.by_ref().count(), 66);
        assert_eq!(clear_bits.next(), None);
    }

    // ========== 综合 / 边界 ==========

    #[test]
    fn test_clone() {
        let mut bm1 = BitMap::try_new(64).unwrap();
        bm1.set(5).unwrap();
        let mut bm2 = bm1.clone();
        bm2.clear(5).unwrap();
        assert!(bm1.get(5).unwrap());
        assert!(!bm2.get(5).unwrap());
    }

    #[test]
    fn test_capacity_non_multiple() {
        let bm = BitMap::try_new(1).unwrap();
        assert_eq!(bm.capacity(), 64);
        let bm = BitMap::try_new(65).unwrap();
        assert_eq!(bm.capacity(), 128);
        let bm = BitMap::try_new(128).unwrap();
        assert_eq!(bm.capacity(), 128);
    }

    #[test]
    fn test_is_all_clear() {
        let mut bm = BitMap::try_new(64).unwrap();
        assert!(bm.is_all_clear());
        bm.set(0).unwrap();
        assert!(!bm.is_all_clear());
        bm.clear(0).unwrap();
        assert!(bm.is_all_clear());
    }

    /// 性能测试，命令行
    /// ```sh
    ///  # cargo test -p aurora-toolkit-core --release --lib test_performance -- --nocapture --include-ignored
    ///  cargo test -p aurora-toolkit-core --release --lib map::bit_map_test::tests::test_performance -- --exact --nocapture --include-ignored
    /// ```
    ///  * --release：使用 release 优化，效果等同于之前的 cargo run --release
    ///  * --lib：只编译库的单元测试，避免编译其他测试目标。
    ///  * test_performance：按测试名过滤，只运行这个测试。
    ///  * --exact: 精确匹配测试名
    ///  * -- --nocapture: 让测试过程中 println! 打印的内容直接显示出来；否则测试框架会捕获输出。
    ///  * --include-ignored: 运行包括忽略的测试用例。也可 --ignored:只运行忽略的测试用例
    #[test]
    #[ignore]
    fn test_performance() {
        fn calc_num_prime(map: &mut BitMap, calc_num: usize) {
            let mut prime = 1usize;

            loop {
                match map.next_set_bit(prime).unwrap() {
                    None => break,
                    Some(next_prime) => prime = next_prime + 1,
                }

                // println!("{} {} {}", calc_num, prime, prime * calc_num);
                match map.clear(prime * calc_num - 1) {
                    Ok(_) => (),
                    Err(_) => break,
                }

                if calc_num <= prime {
                    break;
                }
            }
        }

        fn calc_num_composite(map: &mut BitMap, calc_num: usize) {
            let mut prime = 1usize;

            loop {
                match map.next_set_bit(prime).unwrap() {
                    None => break,
                    Some(next_prime) => prime = next_prime + 1,
                }

                // println!("{} {} {}", calc_num, prime, prime * calc_num);
                match map.clear(prime * calc_num - 1) {
                    Ok(_) => (),
                    Err(_) => break,
                }

                // calc_num 是prime整倍数 等同于 if calc_num % prime == 0
                if calc_num.is_multiple_of(prime) {
                    break;
                }
            }
        }

        fn calc_prime_run(bit_map: &mut BitMap, number: usize) -> Result<(), BitMapError> {
            // 只用计算到一半即可，一半以上 即便乘以最小的质数2 也会超出
            let half = number / 2;
            for i in 2..=half {
                if bit_map.get(i - 1)? {
                    calc_num_prime(bit_map, i);
                } else {
                    calc_num_composite(bit_map, i);
                }
            }

            Ok(())
        }

        fn calc_prime(number: usize, print_last: usize) -> Result<usize, BitMapError> {
            let mut bit_map = BitMap::try_new(number)?;
            bit_map.set_all();
            bit_map.clear(0)?;

            let t0 = Instant::now();

            calc_prime_run(&mut bit_map, number)?;

            let period = t0.elapsed().as_millis();

            let prime_size = bit_map.cardinality();
            println!("Prime number: {}", prime_size);
            println!("Times: {} ms", period);

            let mut index = number;
            for _ in 0..print_last {
                match bit_map.previous_set_bit(index) {
                    Err(_) => break,
                    Ok(None) => break,
                    Ok(Some(previous_number)) => {
                        println!("Prime number: {}", previous_number + 1);
                        index = previous_number;
                    }
                }
            }
            Ok(prime_size)
        }

        let size = calc_prime(100_000_000, 10).unwrap();
        assert_eq!(size, 5761455);

        let size = calc_prime(1_000_000_000, 10).unwrap();
        assert_eq!(size, 50847534);
    }
}
