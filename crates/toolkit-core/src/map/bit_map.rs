//! 定长二进制位图 [`BitMap`]。
//!
//! 位图按 64 位一行（`u64`）存储，适合需要密集表示布尔状态、并支持快速位查找的场景。
//!
//! # 特性
//!
//! - 固定长度：创建时指定总位数，索引范围为 `0..len`；
//! - 按位读写：[`BitMap::set`]、[`BitMap::clear`]、[`BitMap::get`]、[`BitMap::flip`]；
//! - 批量操作：[`BitMap::set_all`]、[`BitMap::clear_all`]；
//! - 统计与判定：[`BitMap::cardinality`] 统计置位数量，[`BitMap::is_all_clear`] 判断是否全为 0；
//! - 位查找：[`BitMap::next_set_bit`]、[`BitMap::next_clear_bit`] 向后查找，
//!   [`BitMap::previous_set_bit`]、[`BitMap::previous_clear_bit`] 向前查找；
//! - 迭代：[`BitMap::iter`] 按索引顺序惰性产出每个位的布尔值；
//! - 索引迭代：[`BitMap::iter_set_bits`]、[`BitMap::iter_clear_bits`] 按索引顺序产出
//!   置位位或清零位的位置；
//! - 调试打印：[`BitMap::print_binary`]、[`BitMap::print_binary_range`]。
//!
//! # 示例
//!
//! ```
//! use aurora_toolkit_core::map::bit_map::BitMap;
//!
//! let mut bm = BitMap::try_new(70).unwrap();
//! bm.set(5).unwrap();
//! bm.set(69).unwrap();
//!
//! assert!(bm.get(5).unwrap());
//! assert_eq!(bm.cardinality(), 2);
//! assert_eq!(bm.next_set_bit(0).unwrap(), Some(5));
//! assert_eq!(bm.next_set_bit(6).unwrap(), Some(69));
//! assert_eq!(bm.previous_set_bit(70).unwrap(), Some(69));
//! ```

use std::fmt;
use std::iter::FusedIterator;

/// 位图操作可能返回的错误类型。
#[derive(Debug)]
pub enum BitMapError {
    /// 参数错误，携带具体描述
    InvalidArgument(String),
    /// 越界错误，携带越界索引
    OutOfBounds(usize),
    /// 内部错误
    Internal(String),
}

impl fmt::Display for BitMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BitMapError::InvalidArgument(msg) => write!(f, "InvalidArgument: {}", msg),
            BitMapError::OutOfBounds(msg) => write!(f, "OutOfBounds: Index out of bounds {}", msg),
            BitMapError::Internal(msg) => write!(f, "Internal: {}", msg),
        }
    }
}

impl std::error::Error for BitMapError {}

/// 定长二进制位图，按 64 位一行存储。
///
/// 通过 [`BitMap::try_new`] 创建，长度在创建后不可变。
#[derive(Debug, Clone)]
pub struct BitMap {
    data: Vec<u64>,
    /// 总长度：初始化时传入
    length: usize,
}

/// [`BitMap::iter`] 返回的惰性迭代器。
///
/// 按索引 `0..BitMap::len()` 的顺序产出每个位的值：置位为 `true`，清零为
/// `false`。迭代器只持有位图的不可变借用，不复制底层数据。
#[derive(Debug, Clone)]
pub struct BitMapIter<'a> {
    /// 尚未读取的 `u64` 行。
    rows: std::slice::Iter<'a, u64>,
    /// 当前正在逐位消费的行；最低位是下一位待产出的位。
    current_row: u64,
    /// 当前行中尚未消费的有效位数，范围 `0..=64`。
    row_bits_left: usize,
    /// 整个位图中尚未产出的位数。
    remaining: usize,
}

impl<'a> BitMapIter<'a> {
    /// 从位图创建迭代器。
    fn new(bitmap: &'a BitMap) -> Self {
        Self {
            rows: bitmap.data.iter(),
            current_row: 0,
            row_bits_left: 0,
            remaining: bitmap.length,
        }
    }
}

impl Iterator for BitMapIter<'_> {
    type Item = bool;

    fn next(&mut self) -> Option<bool> {
        if self.remaining == 0 {
            return None;
        }

        // 当前行已经消费完时，再装载下一行。
        if self.row_bits_left == 0 {
            self.current_row = *self.rows.next()?;
            // 最后一行可能不足 64 位，只能消费 remaining 指定的有效位数。
            self.row_bits_left = self.remaining.min(BitMap::BITS_PER_ROW);
        }

        let value = self.current_row & 1 != 0;
        self.current_row >>= 1;
        self.row_bits_left -= 1;
        self.remaining -= 1;
        Some(value)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

/// 精确数量：在任意时刻都精确知道还剩多少元素
/// 调用 next() 后 len() 会准确减少
impl ExactSizeIterator for BitMapIter<'_> {}

/// 熔断迭代器：一旦 next() 返回 None，之后再调用也永远返回 None
impl FusedIterator for BitMapIter<'_> {}

/// [`BitMap::iter_set_bits`] 与 [`BitMap::iter_clear_bits`] 返回的索引迭代器。
///
/// 按索引递增顺序产出满足条件的位索引。迭代器按 64 位一行扫描位图，
/// 使用 `trailing_zeros()` 一次跳过不需要的位，不逐位调用 [`BitMap::get`]。
#[derive(Debug, Clone)]
pub struct BitMapIndexIter<'a> {
    /// 尚未读取的 `u64` 行；当前行已经由 `current_row` 单独保存。
    rows: std::slice::Iter<'a, u64>,
    /// 当前正在扫描的 `u64` 行。
    current_row: u64,
    /// 当前行第 0 位对应的全局索引。
    row_start: usize,
    /// 当前行中有效的位数，最后一行可能小于 64。
    row_valid_bits: usize,
    /// 当前行中下一个待检查的位偏移，范围 `0..=row_valid_bits`。
    next_bit: usize,
    /// 整个位图中尚未检查过的位数，用于确定遍历终点。
    remaining: usize,
    /// 为 `true` 时查找值为 1 的位，为 `false` 时查找值为 0 的位。
    want_one: bool,
}

impl<'a> BitMapIndexIter<'a> {
    /// 从位图创建索引迭代器。
    fn new(bitmap: &'a BitMap, want_one: bool) -> Self {
        let mut rows = bitmap.data.iter();
        let current_row = rows.next().copied().unwrap_or(0);
        Self {
            rows,
            current_row,
            row_start: 0,
            row_valid_bits: bitmap.length.min(BitMap::BITS_PER_ROW),
            next_bit: 0,
            remaining: bitmap.length,
            want_one,
        }
    }
}

impl Iterator for BitMapIndexIter<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        loop {
            if self.remaining == 0 {
                return None;
            }

            // 当前行已经扫描完，装载下一行。
            if self.next_bit >= self.row_valid_bits {
                let Some(&row) = self.rows.next() else {
                    self.remaining = 0;
                    return None;
                };
                self.current_row = row;
                self.row_start += BitMap::BITS_PER_ROW;
                // 最后一行可能不足 64 位，只检查 remaining 指定的有效位数。
                self.row_valid_bits = self.remaining.min(BitMap::BITS_PER_ROW);
                self.next_bit = 0;
            }

            // 只保留当前行中 [next_bit, row_valid_bits) 范围内的候选位。
            let start_mask = BitMap::FULL_ROW << self.next_bit;
            let end_mask = if self.row_valid_bits == BitMap::BITS_PER_ROW {
                BitMap::FULL_ROW
            } else {
                (BitMap::ONE_BIT << self.row_valid_bits) - 1
            };
            let target_bits = if self.want_one {
                self.current_row
            } else {
                !self.current_row
            };
            let candidates = target_bits & start_mask & end_mask;

            if candidates != 0 {
                // trailing_zeros 直接给出最低候选位的偏移，跳过中间的无效位。
                let bit_index = candidates.trailing_zeros() as usize;
                let skipped = bit_index - self.next_bit + 1;
                self.next_bit = bit_index + 1;
                self.remaining -= skipped;
                return Some(self.row_start + bit_index);
            }

            // 当前行剩余部分没有目标位，整段跳过。
            let skipped = self.row_valid_bits - self.next_bit;
            self.next_bit = self.row_valid_bits;
            self.remaining -= skipped;
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, Some(self.remaining))
    }
}

/// 熔断迭代器：一旦 next() 返回 None，之后再调用也永远返回 None
impl FusedIterator for BitMapIndexIter<'_> {}

impl BitMap {
    const BITS_PER_ROW: usize = 64;
    const ZERO_ROW: u64 = 0u64;
    const FULL_ROW: u64 = !0u64;
    const ONE_BIT: u64 = 1u64;

    /// 创建，传入长度
    pub fn try_new(length: usize) -> Result<BitMap, BitMapError> {
        if length == 0 {
            return Err(BitMapError::InvalidArgument(
                "Bitmap size cannot be 0".to_string(),
            ));
        }

        let array_size = (length - 1) / Self::BITS_PER_ROW + 1;

        let bit_map = BitMap {
            data: vec![Self::ZERO_ROW; array_size],
            length,
        };
        Ok(bit_map)
    }

    /// 全局索引 → 行列索引
    fn get_row_bit(index: usize) -> (usize, usize) {
        let row_index = index / Self::BITS_PER_ROW;
        let bit_index = index % Self::BITS_PER_ROW;
        (row_index, bit_index)
    }

    /// 行列索引 → 全局索引
    #[inline]
    fn get_global_index(row_index: usize, bit_index: usize) -> usize {
        row_index * Self::BITS_PER_ROW + bit_index
    }

    /// 设置指定索引的值
    #[inline]
    pub fn set_value(&mut self, index: usize, value: bool) -> Result<(), BitMapError> {
        if index >= self.length {
            return Err(BitMapError::OutOfBounds(index));
        }
        let (row_index, bit_index) = Self::get_row_bit(index);
        if value {
            self.data[row_index] |= Self::ONE_BIT << bit_index;
        } else {
            self.data[row_index] &= !(Self::ONE_BIT << bit_index);
        }
        Ok(())
    }

    /// 设置指定索引的位为1
    #[inline]
    pub fn set(&mut self, index: usize) -> Result<(), BitMapError> {
        self.set_value(index, true)
    }

    /// 清除指定索引的位（设置为 0）
    #[inline]
    pub fn clear(&mut self, index: usize) -> Result<(), BitMapError> {
        self.set_value(index, false)
    }

    /// 指定位的值
    #[inline]
    pub fn get(&self, index: usize) -> Result<bool, BitMapError> {
        if index >= self.length {
            return Err(BitMapError::OutOfBounds(index));
        }
        let (row_index, bit_index) = Self::get_row_bit(index);
        Ok(self.data[row_index] & (Self::ONE_BIT << bit_index) != 0)
    }

    /// 翻转指定位置
    #[inline]
    pub fn flip(&mut self, index: usize) -> Result<(), BitMapError> {
        if index >= self.length {
            return Err(BitMapError::OutOfBounds(index));
        }
        let (row_index, bit_index) = Self::get_row_bit(index);
        self.data[row_index] ^= Self::ONE_BIT << bit_index;
        Ok(())
    }

    /// 将全部有效位设置为 1；超出总长度的尾部高位保持为 0。
    pub fn set_all(&mut self) {
        self.data.fill(Self::FULL_ROW);
        let last_len = self.length % Self::BITS_PER_ROW;
        if last_len != 0 {
            let used_mask = (Self::ONE_BIT << last_len) - 1;
            let last_index = self.data.len() - 1;
            self.data[last_index] &= used_mask;
        }
    }

    /// 清除所有
    pub fn clear_all(&mut self) {
        self.data.fill(Self::ZERO_ROW);
    }

    /// 返回为 true 的数量
    pub fn cardinality(&self) -> usize {
        self.data.iter().map(|x| x.count_ones() as usize).sum()
    }

    /// 是否没有任何位为 true
    pub fn is_all_clear(&self) -> bool {
        for row in &self.data {
            // u64 原生实现了 count_ones
            if row.count_ones() > 0 {
                return false;
            }
        }
        true
    }

    /// 获取总长度
    #[inline]
    pub fn len(&self) -> usize {
        self.length
    }

    /// 是否为空
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    /// 返回当前实际使用的存储空间位数
    #[inline]
    pub fn capacity(&self) -> usize {
        self.data.len() * Self::BITS_PER_ROW
    }

    /// 返回按索引递增顺序遍历所有位的惰性迭代器。
    ///
    /// 第 `i` 次产出对应索引 `i` 的位值：置位为 `true`，清零为 `false`。
    /// 迭代器恰好产出 [`BitMap::len`] 个值，不包含最后一行中超出长度的填充位。
    ///
    /// # 原理
    ///
    /// [`BitMap`] 把连续的 64 个位存成一个 `u64` 行，索引 `i` 对应第
    /// `i / 64` 行的第 `i % 64` 位。迭代器并不为每个索引调用
    /// [`BitMap::get`]，而是按行处理：
    ///
    /// 1. 从 `data` 中取出下一个 `u64` 行；
    /// 2. 用 `row & 1` 判断最低位，即当前要产出的位；
    /// 3. 用 `row >>= 1` 把下一位移到最低位，继续消费当前行；
    /// 4. 当前行消费完后，再取下一行；
    /// 5. 用剩余位数 `remaining` 控制结束，忽略最后一行的填充高位。
    ///
    /// 因此每行只需从内存读取一次，之后的位都在寄存器中通过移位取得；
    /// 同时迭代器是惰性的，只在实际调用 [`Iterator::next`] 时前进，不会预先
    /// 分配一个 `Vec<bool>`。
    ///
    /// # 复杂度
    ///
    /// 遍历全部位的时间复杂度为 O(`len`)，每次 `next` 均摊 O(1)，额外空间
    /// 复杂度为 O(1)。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::map::bit_map::BitMap;
    ///
    /// let mut bm = BitMap::try_new(70).unwrap();
    /// bm.set(5).unwrap();
    /// bm.set(69).unwrap();
    ///
    /// let bits: Vec<bool> = bm.iter().collect();
    /// assert_eq!(bits.len(), 70);
    /// assert!(bits[5]);
    /// assert!(bits[69]);
    /// assert_eq!(bits.iter().filter(|&&bit| bit).count(), 2);
    /// ```
    pub fn iter(&self) -> BitMapIter<'_> {
        BitMapIter::new(self)
    }

    /// 返回按索引递增顺序遍历所有置位位的惰性迭代器。
    ///
    /// 每个产出值是值为 `true` 的位索引，范围 `0..self.len()`。如果位图全为
    /// 0，迭代器不会产出任何值。
    ///
    /// # 原理
    ///
    /// 与 [`BitMap::iter`] 逐个读取每个位不同，本迭代器按 `u64` 行查找目标位：
    ///
    /// 1. 用 `row & 1` 的同类思路准备当前行的候选位，对置位迭代器直接使用
    ///    `current_row`，对清零迭代器使用 `!current_row`；
    /// 2. 用起始掩码和结束掩码只保留当前偏移到有效长度之间的位；
    /// 3. 用 `trailing_zeros()` 直接定位最低的候选位，它对应下一个目标索引；
    /// 4. 从该位置之后继续扫描当前行；整行没有目标位时直接跳到下一行；
    /// 5. 最后一行通过有效位掩码截断，不会产出超出 `len` 的填充位。
    ///
    /// 因此稀疏位图不必逐位检查所有 0 位，`trailing_zeros()` 一次就能跳过
    /// 连续的无效位。
    ///
    /// # 复杂度
    ///
    /// 需要扫描的行数为 O(`len / 64`)，每产出一个索引额外执行一次常数时间的
    /// 位操作；额外空间复杂度为 O(1)。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::map::bit_map::BitMap;
    ///
    /// let mut bm = BitMap::try_new(70).unwrap();
    /// bm.set(5).unwrap();
    /// bm.set(69).unwrap();
    ///
    /// let set_bits: Vec<usize> = bm.iter_set_bits().collect();
    /// assert_eq!(set_bits, vec![5, 69]);
    /// ```
    pub fn iter_set_bits(&self) -> BitMapIndexIter<'_> {
        BitMapIndexIter::new(self, true)
    }

    /// 返回按索引递增顺序遍历所有清零位的惰性迭代器。
    ///
    /// 每个产出值是值为 `false` 的位索引，范围 `0..self.len()`。如果位图全为
    /// 1，迭代器不会产出任何值。
    ///
    /// # 原理
    ///
    /// 与 [`BitMap::iter_set_bits`] 相同，按 `u64` 行扫描并用 `trailing_zeros()`
    /// 定位候选位，区别只是把 `current_row` 取反后再查找，因此一次跳过的是
    /// 连续的 1 位。最后一行仍通过长度掩码忽略填充位，不会把填充的 0 误认为
    /// 有效位。
    ///
    /// # 复杂度
    ///
    /// 需要扫描的行数为 O(`len / 64`)，每产出一个索引额外执行一次常数时间的
    /// 位操作；额外空间复杂度为 O(1)。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::map::bit_map::BitMap;
    ///
    /// let mut bm = BitMap::try_new(4).unwrap();
    /// bm.set(1).unwrap();
    ///
    /// let clear_bits: Vec<usize> = bm.iter_clear_bits().collect();
    /// assert_eq!(clear_bits, vec![0, 2, 3]);
    /// ```
    pub fn iter_clear_bits(&self) -> BitMapIndexIter<'_> {
        BitMapIndexIter::new(self, false)
    }

    /// 查找：获取下一个为1的index
    /// 从start_index 往后找，从start_index = 0 的下一个就是 index=0
    #[inline]
    pub fn next_set_bit(&self, start_index: usize) -> Result<Option<usize>, BitMapError> {
        if start_index >= self.length {
            return Err(BitMapError::OutOfBounds(start_index));
        }

        let (row_start, bit_start) = Self::get_row_bit(start_index);
        // 起始行要先屏蔽 bit_start 之前的位，避免找到比 start_index 更小的 1。
        let row = self.data[row_start] & (Self::FULL_ROW << bit_start);
        // trailing_zeros 给出最低的置位位偏移，即该行中第一个置位位。
        if row != 0 {
            return Ok(Some(Self::get_global_index(
                row_start,
                row.trailing_zeros() as usize,
            )));
        }
        // 后续整行都没有起始偏移，任一非零行的最低置位位就是结果。
        for (offset, &row) in self.data[row_start + 1..].iter().enumerate() {
            if row != 0 {
                return Ok(Some(Self::get_global_index(
                    row_start + 1 + offset,
                    row.trailing_zeros() as usize,
                )));
            }
        }

        Ok(None)
    }

    /// 查找：获取下一个为0的index
    /// 从start_index 往后找，从start_index = 0 的下一个就是 index=0
    #[inline]
    pub fn next_clear_bit(&self, start_index: usize) -> Result<Option<usize>, BitMapError> {
        if start_index >= self.length {
            return Err(BitMapError::OutOfBounds(start_index));
        }

        let (row_start, bit_start) = Self::get_row_bit(start_index);
        let last_row = self.data.len() - 1;
        // 最后一行可能不足 64 位；超出 length 的填充位取反后会变成 1，
        // 必须用掩码排除，否则可能返回越界索引。
        let last_size = (self.length - 1) % Self::BITS_PER_ROW + 1;
        let last_mask = Self::FULL_ROW >> (Self::BITS_PER_ROW - last_size);
        // 起始行还要同时满足“从 start_index 开始”和“只取有效位”两个限制。
        let first_mask = if row_start == last_row {
            last_mask
        } else {
            Self::FULL_ROW
        };
        let candidates = (!self.data[row_start]) & (Self::FULL_ROW << bit_start) & first_mask;
        if candidates != 0 {
            return Ok(Some(Self::get_global_index(
                row_start,
                candidates.trailing_zeros() as usize,
            )));
        }

        if row_start < last_row {
            // 中间行都是有效满行，直接找第一个清零位。
            for (offset, &row) in self.data[row_start + 1..last_row].iter().enumerate() {
                if row != Self::FULL_ROW {
                    let candidates = !row;
                    return Ok(Some(Self::get_global_index(
                        row_start + 1 + offset,
                        candidates.trailing_zeros() as usize,
                    )));
                }
            }
            // 末行仍要套用有效位掩码，排除未使用的填充位。
            let candidates = (!self.data[last_row]) & last_mask;
            if candidates != 0 {
                return Ok(Some(Self::get_global_index(
                    last_row,
                    candidates.trailing_zeros() as usize,
                )));
            }
        }

        Ok(None)
    }

    /// 查找：获取前一个为1的index
    /// 从start_index 往前找，start_index = self.length 的前一个 就是 self.length -1
    #[inline]
    pub fn previous_set_bit(&self, start_index: usize) -> Result<Option<usize>, BitMapError> {
        if start_index > self.length {
            return Err(BitMapError::OutOfBounds(start_index));
        }
        if start_index == 0 {
            return Ok(None);
        }

        // previous_* 把 start_index 当作开区间上界：只查找 < start_index 的位，
        // 因此先减 1 得到本次实际起点。
        let search_from = start_index - 1;
        let (row_start, bit_start) = Self::get_row_bit(search_from);
        // 只保留 0..=bit_start，屏蔽 search_from 之后的位。
        let low_mask = Self::FULL_ROW >> (Self::BITS_PER_ROW - bit_start - 1);
        let masked = self.data[row_start] & low_mask;
        if masked != 0 {
            // leading_zeros 换算成该行中最高的置位位，即向前最近的 1。
            let bit_index = Self::BITS_PER_ROW - masked.leading_zeros() as usize - 1;
            return Ok(Some(Self::get_global_index(row_start, bit_index)));
        }
        // 从起始行前一行开始反向扫描，每行取最高的置位位。
        for (offset, &row) in self.data[..row_start].iter().rev().enumerate() {
            if row != 0 {
                let bit_index = Self::BITS_PER_ROW - row.leading_zeros() as usize - 1;
                return Ok(Some(Self::get_global_index(
                    row_start - 1 - offset,
                    bit_index,
                )));
            }
        }
        Ok(None)
    }

    /// 查找：获取前一个为0的index
    /// 从start_index 往前找，start_index = self.length 的前一个 就是 self.length -1
    #[inline]
    pub fn previous_clear_bit(&self, start_index: usize) -> Result<Option<usize>, BitMapError> {
        if start_index > self.length {
            return Err(BitMapError::OutOfBounds(start_index));
        }
        if start_index == 0 {
            return Ok(None);
        }

        // 同样把 start_index 当作开区间上界，先换算为实际起点。
        let search_from = start_index - 1;
        let (row_start, bit_start) = Self::get_row_bit(search_from);
        // 当前行取反后原来的 0 会变成 1；再用掩码限定到 search_from 以内。
        let low_mask = Self::FULL_ROW >> (Self::BITS_PER_ROW - bit_start - 1);
        let masked = (!self.data[row_start]) & low_mask;
        if masked != 0 {
            // 取反后的最高置位位，就是向前最近的 0。
            let bit_index = Self::BITS_PER_ROW - masked.leading_zeros() as usize - 1;
            return Ok(Some(Self::get_global_index(row_start, bit_index)));
        }
        // 中间行都是有效位；某行取反后非零时，最高置位位即目标索引。
        for (offset, &row) in self.data[..row_start].iter().rev().enumerate() {
            if row != Self::FULL_ROW {
                let bit_index = Self::BITS_PER_ROW - (!row).leading_zeros() as usize - 1;
                return Ok(Some(Self::get_global_index(
                    row_start - 1 - offset,
                    bit_index,
                )));
            }
        }
        Ok(None)
    }

    /// 以 `row | binary | index` 表格形式打印整个位图的二进制内容。
    pub fn print_binary(&self) -> Result<String, BitMapError> {
        self.print_binary_range(0, self.length - 1)
    }

    /// 打印指定范围的二进制
    pub fn print_binary_range(
        &self,
        start_index: usize,
        end_index: usize,
    ) -> Result<String, BitMapError> {
        if end_index >= self.length {
            return Err(BitMapError::OutOfBounds(end_index));
        }

        if start_index > end_index {
            return Err(BitMapError::InvalidArgument(
                "Start index out of end index".to_string(),
            ));
        }

        let (start_row_index, _) = Self::get_row_bit(start_index);
        let (end_row_index, end_bit_index) = Self::get_row_bit(end_index);

        let mut output = format!("{:<6} | {:^64} | {:^29}", "row", "binary", "index");
        for (offset, &row) in self.data[start_row_index..=end_row_index]
            .iter()
            .enumerate()
        {
            let row_index = start_row_index + offset;
            let (bits, high_index) = if row_index == end_row_index {
                (
                    format!("{:064b}", row)
                        [Self::BITS_PER_ROW - end_bit_index - 1..Self::BITS_PER_ROW]
                        .to_string(),
                    end_index,
                )
            } else {
                (
                    format!("{:064b}", row),
                    Self::BITS_PER_ROW * (row_index + 1) - 1,
                )
            };

            let line = format!(
                "{:<6} | {:>64} | {:>12} --- {:<12}",
                row_index,
                bits,
                high_index,
                Self::BITS_PER_ROW * row_index
            );
            output.push('\n');
            output.push_str(&line);
        }

        Ok(output)
    }
}
