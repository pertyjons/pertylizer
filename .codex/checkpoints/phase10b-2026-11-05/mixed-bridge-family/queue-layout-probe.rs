use std::{alloc::Layout, sync::atomic::AtomicUsize};
use ringbuf::{HeapRb, traits::Split};
#[repr(align(256))]
struct Aligned([u8; 256]);
fn probe<T>(name: &str, places: usize) {
    let mut queue = None;
    let make = allocation_counter::measure(|| queue = Some(HeapRb::<T>::new(places)));
    let mut halves = None;
    let split = allocation_counter::measure(|| halves = Some(queue.take().unwrap().split()));
    let array = Layout::array::<T>(places).unwrap().size();
    let body = Layout::new::<[AtomicUsize; 2]>()
        .extend(Layout::new::<HeapRb<T>>()).unwrap().0.pad_to_align().size();
    assert_eq!(make.count_total, 1);
    assert_eq!(make.bytes_current, i64::try_from(array).unwrap());
    assert_eq!(split.count_total, 1);
    assert_eq!(split.bytes_current, i64::try_from(body).unwrap());
    assert_eq!(make.bytes_max, u64::try_from(array).unwrap());
    assert_eq!(split.bytes_max, u64::try_from(body).unwrap());
    let (producer, consumer) = halves.take().unwrap();
    let drop_producer = allocation_counter::measure(|| drop(producer));
    assert_eq!(drop_producer.count_total, 0);
    assert_eq!(drop_producer.count_current, 0);
    assert_eq!(drop_producer.bytes_current, 0);
    let drop_halves = allocation_counter::measure(|| drop(consumer));
    assert_eq!(drop_halves.count_total, 0);
    assert_eq!(drop_halves.count_current, -2);
    assert_eq!(drop_halves.bytes_current, -i64::try_from(array + body).unwrap());
    println!("{name} places={places} element={} rb_size={} rb_align={} array={array} split_arc={body} naive_arc={}",
        size_of::<T>(), size_of::<HeapRb<T>>(), align_of::<HeapRb<T>>(), size_of::<[AtomicUsize; 2]>() + size_of::<HeapRb<T>>());
}
fn main() {
    use synth_engine_v2::stream::{MixedTransferCommand, MixedTransferResult};
    // The aligned payload is never initialized or read; it tests layout only.
    let _unused_payload_len = Aligned([0; 256]).0.len();
    for n in [1, 3, 17, 257] { probe::<u8>("u8", n); probe::<u64>("u64", n); probe::<Aligned>("aligned256", n); probe::<MixedTransferCommand>("actual_command", n); probe::<MixedTransferResult>("actual_result", n); }
}
