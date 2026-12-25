#[cfg(test)]
mod tests {
    use crate::map::bit_map::{BitMap, BitMapError};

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
        assert_eq!(
            bm.get(1).unwrap_err().to_string(),
            "OutOfBounds: Index out of bounds"
        );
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
}
