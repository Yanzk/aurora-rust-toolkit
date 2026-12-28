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

/// 位图操作可能返回的错误类型。
#[derive(Debug)]
pub enum BitMapError {
    /// 参数错误，携带具体描述
    InvalidArgument(String),
    /// 越界错误，携带具体描述
    OutOfBounds(String),
    /// 内部错误
    Internal(String),
}

impl fmt::Display for BitMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BitMapError::InvalidArgument(msg) => write!(f, "InvalidArgument: {}", msg),
            BitMapError::OutOfBounds(msg) => write!(f, "OutOfBounds: {}", msg),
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
    fn get_global_index(row_index: usize, bit_index: usize) -> usize {
        row_index * Self::BITS_PER_ROW + bit_index
    }

    /// 设置指定索引的值
    pub fn set_value(&mut self, index: usize, value: bool) -> Result<(), BitMapError> {
        if index >= self.length {
            return Err(BitMapError::OutOfBounds("Index out of bounds".to_string()));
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
    pub fn set(&mut self, index: usize) -> Result<(), BitMapError> {
        self.set_value(index, true)
    }

    /// 清除指定索引的位（设置为 0）
    pub fn clear(&mut self, index: usize) -> Result<(), BitMapError> {
        self.set_value(index, false)
    }

    /// 指定位的值
    pub fn get(&self, index: usize) -> Result<bool, BitMapError> {
        if index >= self.length {
            return Err(BitMapError::OutOfBounds("Index out of bounds".to_string()));
        }
        let (row_index, bit_index) = Self::get_row_bit(index);
        Ok(self.data[row_index] & (Self::ONE_BIT << bit_index) != 0)
    }

    /// 翻转指定位置
    pub fn flip(&mut self, index: usize) -> Result<(), BitMapError> {
        if index >= self.length {
            return Err(BitMapError::OutOfBounds("Index out of bounds".to_string()));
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
    pub fn len(&self) -> usize {
        self.length
    }

    /// 是否为空
    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    /// 返回当前实际使用的存储空间位数
    pub fn capacity(&self) -> usize {
        self.data.len() * Self::BITS_PER_ROW
    }

    /// 查找：获取下一个为1的index
    /// 从start_index 往后找，从start_index = 0 的下一个就是 index=0
    pub fn next_set_bit(&self, start_index: usize) -> Result<Option<usize>, BitMapError> {
        if start_index >= self.length {
            return Err(BitMapError::OutOfBounds(
                "Start index out of bounds".to_string(),
            ));
        }

        let (row_start, bit_start) = Self::get_row_bit(start_index);

        for (offset, &row) in self.data[row_start..].iter().enumerate() {
            let row_index = row_start + offset;
            let mask = if row_index == row_start {
                Self::FULL_ROW << bit_start
            } else {
                Self::FULL_ROW
            };

            let masked = row & mask;
            if masked != 0 {
                let bit_index = masked.trailing_zeros() as usize;
                return Ok(Some(Self::get_global_index(row_index, bit_index)));
            }
        }

        Ok(None)
    }

    /// 查找：获取下一个为0的index
    /// 从start_index 往后找，从start_index = 0 的下一个就是 index=0
    pub fn next_clear_bit(&self, start_index: usize) -> Result<Option<usize>, BitMapError> {
        if start_index >= self.length {
            return Err(BitMapError::OutOfBounds(
                "Start index out of bounds".to_string(),
            ));
        }

        let (row_start, bit_start) = Self::get_row_bit(start_index);

        let last_size = (self.length - 1) % Self::BITS_PER_ROW + 1;
        let last_valid_mask = Self::FULL_ROW >> (Self::BITS_PER_ROW - last_size);

        for row_index in row_start..self.data.len() {
            let start_mask = if row_index == row_start {
                Self::FULL_ROW << bit_start
            } else {
                Self::FULL_ROW
            };
            let end_mask = if row_index == self.data.len() - 1 {
                last_valid_mask
            } else {
                Self::FULL_ROW
            };

            let masked = (!self.data[row_index]) & start_mask & end_mask;
            if masked != 0 {
                let bit_index = masked.trailing_zeros() as usize;
                return Ok(Some(Self::get_global_index(row_index, bit_index)));
            }
        }

        Ok(None)
    }

    /// 查找：获取前一个为1的index
    /// 从start_index 往前找，start_index = self.length 的前一个 就是 self.length -1
    pub fn previous_set_bit(&self, start_index: usize) -> Result<Option<usize>, BitMapError> {
        if start_index > self.length {
            return Err(BitMapError::OutOfBounds(
                "Start index out of bounds".to_string(),
            ));
        }
        if start_index == 0 {
            return Ok(None);
        }

        // 往前找，必须-1
        let search_from = start_index - 1;
        let (row_start, bit_start) = Self::get_row_bit(search_from);

        for row_index in (0..=row_start).rev() {
            // 保留 [0, search_start] 的低位，高位清零
            let low_mask = if row_index == row_start {
                let low_size = bit_start + 1; // 低位有效位数
                Self::FULL_ROW >> (Self::BITS_PER_ROW - low_size)
            } else {
                Self::FULL_ROW
            };

            let masked = self.data[row_index] & low_mask;
            if masked != 0 {
                // masked 最高位的 1 就是答案
                let bit_index = Self::BITS_PER_ROW - masked.leading_zeros() as usize - 1;
                return Ok(Some(Self::get_global_index(row_index, bit_index)));
            }
        }
        Ok(None)
    }

    /// 查找：获取前一个为0的index
    /// 从start_index 往前找，start_index = self.length 的前一个 就是 self.length -1
    pub fn previous_clear_bit(&self, start_index: usize) -> Result<Option<usize>, BitMapError> {
        if start_index > self.length {
            return Err(BitMapError::OutOfBounds(
                "Start index out of bounds".to_string(),
            ));
        }
        if start_index == 0 {
            return Ok(None);
        }

        // 往前找，必须-1
        let search_from = start_index - 1;
        let (row_start, bit_start) = Self::get_row_bit(search_from);

        for row_index in (0..=row_start).rev() {
            // 保留 [0, search_start] 的低位，高位清零
            let low_mask = if row_index == row_start {
                let low_size = bit_start + 1; // 低位有效位数
                Self::FULL_ROW >> (Self::BITS_PER_ROW - low_size)
            } else {
                Self::FULL_ROW
            };

            // 为了简便计算，直接取反
            let masked = (!self.data[row_index]) & low_mask;
            if masked != 0 {
                // masked 最高位的 1 就是答案
                let bit_index = Self::BITS_PER_ROW - masked.leading_zeros() as usize - 1;
                return Ok(Some(Self::get_global_index(row_index, bit_index)));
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
            return Err(BitMapError::OutOfBounds(
                "End index out of bounds".to_string(),
            ));
        }

        if start_index > end_index {
            return Err(BitMapError::OutOfBounds(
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
