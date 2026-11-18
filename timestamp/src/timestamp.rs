use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime};

use filetime::FileTime;
use rand::Rng;
#[cfg(test)]
use rand::SeedableRng;
#[cfg(test)]
use rand::rngs::StdRng;
use rand::rngs::ThreadRng;

/// タイムスタンプのオフセット最小値（秒）: -5分
const MIN_OFFSET_SECS: i64 = -300;

/// タイムスタンプのオフセット最大値（秒）: +5分
const MAX_OFFSET_SECS: i64 = 300;

enum RngSource {
    Thread(ThreadRng),
    #[cfg(test)]
    Seeded(StdRng),
}

impl RngSource {
    fn random_offset_secs(&mut self) -> i64 {
        match self {
            Self::Thread(rng) => rng.random_range(MIN_OFFSET_SECS..=MAX_OFFSET_SECS),
            #[cfg(test)]
            Self::Seeded(rng) => rng.random_range(MIN_OFFSET_SECS..=MAX_OFFSET_SECS),
        }
    }
}

/// 基準時刻 (`Base Time`) を保持し、各対象エントリへランダム化タイムスタンプ (`Jittered Timestamp`) を適用するモジュール。
pub struct TimestampRandomizer {
    base_time: SystemTime,
    rng: RngSource,
}

impl TimestampRandomizer {
    /// 指定された基準時刻 `base_time` とスレッドローカル乱数生成器で初期化する。
    pub fn new(base_time: SystemTime) -> Self {
        Self {
            base_time,
            rng: RngSource::Thread(rand::rng()),
        }
    }

    /// 決定論的テスト用に固定シードの乱数生成器で初期化する。
    #[cfg(test)]
    pub fn with_seed(base_time: SystemTime, seed: u64) -> Self {
        Self {
            base_time,
            rng: RngSource::Seeded(StdRng::seed_from_u64(seed)),
        }
    }

    /// 指定された `path`（ファイルまたはディレクトリ）のアクセス日時（atime）と
    /// 更新日時（mtime）の両方を、基準時刻 ±5分以内のランダムな時刻に変更する。
    #[allow(deprecated)]
    pub fn apply(&mut self, path: &Path) -> io::Result<()> {
        let offset_secs = self.rng.random_offset_secs();
        let target_time = apply_offset(self.base_time, offset_secs);
        let ft = FileTime::from_system_time(target_time);
        filetime::set_file_times(path, ft, ft)
    }
}

/// 基準時刻 `base_time` に指定秒数 `offset_secs` を加算・減算する。
fn apply_offset(base_time: SystemTime, offset_secs: i64) -> SystemTime {
    if offset_secs >= 0 {
        base_time
            .checked_add(Duration::from_secs(offset_secs as u64))
            .unwrap_or(base_time)
    } else {
        base_time
            .checked_sub(Duration::from_secs(offset_secs.unsigned_abs()))
            .unwrap_or(base_time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::fs;
    use std::time::UNIX_EPOCH;
    use tempfile::tempdir;

    #[test]
    fn apply_offset_handles_boundaries_and_zero() {
        let base_time = UNIX_EPOCH + Duration::from_secs(1_700_000_000);

        assert_eq!(
            apply_offset(base_time, MIN_OFFSET_SECS),
            base_time - Duration::from_secs(300)
        );
        assert_eq!(apply_offset(base_time, 0), base_time);
        assert_eq!(
            apply_offset(base_time, MAX_OFFSET_SECS),
            base_time + Duration::from_secs(300)
        );
    }

    #[test]
    fn apply_updates_file_and_directory_times_within_range_and_varies() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("sample.txt");
        let subdir_path = dir.path().join("subdir");

        fs::write(&file_path, b"hello").unwrap();
        fs::create_dir(&subdir_path).unwrap();

        let base_time = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let min_time = base_time - Duration::from_secs(300);
        let max_time = base_time + Duration::from_secs(300);
        let mut randomizer = TimestampRandomizer::with_seed(base_time, 42);
        let mut distinct_secs = HashSet::new();

        for _ in 0..50 {
            randomizer.apply(&file_path).unwrap();
            let meta = fs::metadata(&file_path).unwrap();
            let mtime = meta.modified().unwrap();
            let atime = meta.accessed().unwrap();

            assert!(mtime >= min_time && mtime <= max_time);
            assert_eq!(
                mtime.duration_since(UNIX_EPOCH).unwrap().as_secs(),
                atime.duration_since(UNIX_EPOCH).unwrap().as_secs()
            );
            distinct_secs.insert(mtime.duration_since(UNIX_EPOCH).unwrap().as_secs());
        }

        assert!(distinct_secs.len() > 1);

        randomizer.apply(&subdir_path).unwrap();
        let dir_meta = fs::metadata(&subdir_path).unwrap();
        let dir_mtime = dir_meta.modified().unwrap();
        let dir_atime = dir_meta.accessed().unwrap();
        assert!(dir_mtime >= min_time && dir_mtime <= max_time);
        assert_eq!(
            dir_mtime.duration_since(UNIX_EPOCH).unwrap().as_secs(),
            dir_atime.duration_since(UNIX_EPOCH).unwrap().as_secs()
        );
    }
}
