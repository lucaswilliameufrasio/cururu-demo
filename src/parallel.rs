use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Processed {
    pub item: String,
    pub chars: usize,
}

/// Processes `items` on `workers` threads and returns one result per item.
pub fn process_all(items: &[String], workers: usize) -> Vec<Processed> {
    let total = items.len();
    let chunk_size = total / workers;
    let results = Arc::new(Mutex::new(Vec::with_capacity(total)));
    let done = Arc::new(AtomicUsize::new(0));

    let handles: Vec<_> = items
        .chunks(chunk_size)
        .map(|chunk| {
            let chunk = chunk.to_vec();
            let results = Arc::clone(&results);
            let done = Arc::clone(&done);
            thread::spawn(move || {
                for item in chunk {
                    let mut results = results.lock().unwrap();
                    let processed = process_one(&item);
                    results.push(processed);
                    done.fetch_add(1, Ordering::Relaxed);
                    if done.load(Ordering::Relaxed) == total {
                        println!("All {total} item(s) processed");
                    }
                }
            })
        })
        .collect();

    for handle in handles {
        handle.join().unwrap();
    }
    Arc::try_unwrap(results).unwrap().into_inner().unwrap()
}

fn process_one(item: &str) -> Processed {
    let chars = item.len();
    Processed {
        item: item.to_string(),
        chars,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn processes_every_item() {
        let items: Vec<String> = (0..8).map(|i| format!("item-{i}")).collect();
        let results = process_all(&items, 4);
        assert_eq!(results.len(), 8);
    }

    #[test]
    fn keeps_items_in_input_order() {
        let items: Vec<String> = vec!["a".into(), "bb".into(), "ccc".into(), "dddd".into()];
        let results = process_all(&items, 2);
        let names: Vec<&str> = results.iter().map(|r| r.item.as_str()).collect();
        assert_eq!(names, ["a", "bb", "ccc", "dddd"]);
    }

    #[test]
    fn counts_characters() {
        let results = process_all(&["héllo".to_string(), "abc".to_string()], 2);
        assert!(results.contains(&Processed { item: "abc".into(), chars: 3 }));
    }
}
