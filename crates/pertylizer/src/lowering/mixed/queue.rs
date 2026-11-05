//! Local adapters preserve the library's owned host-queue boundary.
use super::*;
use synth_engine_v2::{
    quantities::PreparedBytes,
    stream::{
        MixedTransferBudgetQueue, MixedTransferQueueBacking, MixedTransferQueueStorageError,
        MixedTransferQueueStorageQuote,
    },
};
pub(super) struct Ring<T>(HeapRb<T>);
pub(super) struct Writer<T>(HeapProd<T>);
pub(super) struct Reader<T>(HeapCons<T>);
type Refused = MixedTransferQueueStorageError;

pub(super) fn quote<T>(
    places: MixedTransferPlaces,
) -> Result<MixedTransferQueueStorageQuote, Refused> {
    Ring::<T>::storage_quote(places)
}

// The caller's resource assessment includes this construction allowance before
// preparing stream/bridge owners. This component does not certify the rest of
// the family's still-unqualified memory rows or create a Project ledger loan.
pub(super) fn prepare<T>(places: MixedTransferPlaces) -> Result<Ring<T>, MixedPlaybackError> {
    let quote = quote::<T>(places)?;
    Ring::prepare(places, quote.construction_backing_bound()).map_err(MixedPlaybackError::from)
}

impl<T> Ring<T> {
    fn prepare_with(
        places: MixedTransferPlaces,
        allowance: PreparedBytes,
        reserve: impl FnOnce(&mut Vec<T>, usize) -> Result<(), std::collections::TryReserveError>,
    ) -> Result<Self, Refused> {
        let quote = Self::storage_quote(places)?;
        quote.check_allowance(allowance)?;
        let mut buffer = Vec::new();
        reserve(&mut buffer, places.get()).map_err(|_| Refused::Allocation)?;
        if buffer.capacity() != places.get() {
            return Err(Refused::Capacity {
                expected: places,
                actual: MixedTransferPlaces::new(buffer.capacity()),
            });
        }
        if !buffer.is_empty() {
            return Err(Refused::Occupied {
                occupied: MixedTransferPlaces::new(buffer.len()),
            });
        }
        // Safe ringbuf From<Vec<T>> preserves the empty write position. Its Heap
        // conversion fills the uninitialized storage extent to the exact capacity,
        // so into_boxed_slice has no spare capacity to shrink or reallocate.
        let queue = Self(HeapRb::from(buffer));
        quote.validate_unsplit(&queue)?;
        Ok(queue)
    }
}

impl<T> MixedTransferBudgetQueue<T> for Ring<T> {
    fn storage_quote(
        places: MixedTransferPlaces,
    ) -> Result<MixedTransferQueueStorageQuote, Refused> {
        MixedTransferQueueStorageQuote::for_arc_array::<T, HeapRb<T>, Self, Writer<T>, Reader<T>>(
            places,
        )
    }
    fn prepare(places: MixedTransferPlaces, allowance: PreparedBytes) -> Result<Self, Refused> {
        Self::prepare_with(places, allowance, Vec::try_reserve_exact)
    }
    fn unsplit_backing(&self) -> Result<MixedTransferQueueBacking, Refused> {
        let places = self.capacity();
        Ok(MixedTransferQueueBacking::measured(
            places,
            Self::storage_quote(places)?.unsplit_backing_bound(),
        ))
    }
    fn producer_backing(producer: &Writer<T>) -> Result<MixedTransferQueueBacking, Refused> {
        let places = MixedTransferPlaces::new(producer.0.capacity().get());
        Ok(MixedTransferQueueBacking::measured(
            places,
            Self::storage_quote(places)?.producer_view_backing_bound(),
        ))
    }
    fn consumer_backing(consumer: &Reader<T>) -> Result<MixedTransferQueueBacking, Refused> {
        let places = MixedTransferPlaces::new(consumer.0.capacity().get());
        Ok(MixedTransferQueueBacking::measured(
            places,
            Self::storage_quote(places)?.consumer_view_backing_bound(),
        ))
    }
}
impl<T> MixedTransferQueue<T> for Ring<T> {
    type Producer = Writer<T>;
    type Consumer = Reader<T>;
    fn capacity(&self) -> MixedTransferPlaces {
        MixedTransferPlaces::new(self.0.capacity().get())
    }
    fn occupied(&self) -> MixedTransferPlaces {
        MixedTransferPlaces::new(self.0.occupied_len())
    }
    fn split(self) -> (Writer<T>, Reader<T>) {
        let (writer, reader) = self.0.split();
        (Writer(writer), Reader(reader))
    }
}
impl<T> MixedTransferProducer<T> for Writer<T> {
    fn try_push(&mut self, packet: T) -> Result<(), T> {
        self.0.try_push(packet)
    }
}
impl<T> MixedTransferConsumer<T> for Reader<T> {
    fn try_pop(&mut self) -> Option<T> {
        self.0.try_pop()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measured_factory<T>(places: MixedTransferPlaces) {
        let capacity = places.get();
        let mut quote = None;
        assert_eq!(
            allocation_counter::measure(|| quote = Some(Ring::<T>::storage_quote(places).unwrap()))
                .count_total,
            0
        );
        let quote = quote.unwrap();
        let mut queue = None;
        let prepared = allocation_counter::measure(|| {
            queue = Some(Ring::<T>::prepare(places, quote.construction_backing_bound()).unwrap());
        });
        assert_eq!(prepared.count_total, 1);
        assert_eq!(
            prepared.bytes_max,
            u64::try_from(capacity * size_of::<T>()).unwrap()
        );
        assert_eq!(
            u64::try_from(prepared.bytes_current).unwrap(),
            prepared.bytes_max
        );
        let queue = queue.unwrap();
        assert_eq!(queue.capacity(), places);
        assert_eq!(queue.occupied(), MixedTransferPlaces::NONE);
        assert_eq!(
            queue.unsplit_backing().unwrap().backing_bytes().get(),
            prepared.bytes_max + u64::try_from(size_of::<Ring<T>>()).unwrap()
        );
        let mut halves = None;
        let split = allocation_counter::measure(|| halves = Some(queue.split()));
        assert_eq!(split.count_total, 1);
        assert_eq!(u64::try_from(split.bytes_current).unwrap(), split.bytes_max);
        let (producer, consumer) = halves.unwrap();
        let physical = prepared.bytes_max + split.bytes_max;
        assert_eq!(
            quote.producer_view_backing_bound().get(),
            physical + u64::try_from(size_of::<Writer<T>>()).unwrap()
        );
        assert_eq!(
            quote.consumer_view_backing_bound().get(),
            physical + u64::try_from(size_of::<Reader<T>>()).unwrap()
        );
        assert_eq!(
            allocation_counter::measure(|| quote
                .validate_split::<T, Ring<T>>(&producer, &consumer)
                .unwrap())
            .count_total,
            0
        );
        assert_eq!(
            quote.retained_split_backing_bound().get(),
            Ring::<T>::producer_backing(&producer)
                .unwrap()
                .backing_bytes()
                .get()
                + Ring::<T>::consumer_backing(&consumer)
                    .unwrap()
                    .backing_bytes()
                    .get()
        );
        assert!(physical <= quote.construction_backing_bound().get());
        let first = allocation_counter::measure(|| drop(producer));
        assert_eq!(first.count_total, 0);
        assert_eq!(first.bytes_current, 0);
        let last = allocation_counter::measure(|| drop(consumer));
        assert_eq!(last.count_total, 0);
        assert_eq!(last.count_current, -2);
        assert_eq!(last.bytes_current, -i64::try_from(physical).unwrap());
    }

    #[test]
    fn actual_packet_factories_and_split_views_match_physical_backing_and_last_owner_drop() {
        #[repr(align(256))]
        struct Aligned {
            _storage: [u8; 256],
        }
        for capacity in [1, 3, 17, 257] {
            let places = MixedTransferPlaces::new(capacity);
            measured_factory::<MixedTransferCommand>(places);
            measured_factory::<MixedTransferResult>(places);
            measured_factory::<u8>(places);
            measured_factory::<Aligned>(places);
        }
    }

    #[test]
    fn zero_overflow_and_one_byte_short_refuse_without_any_allocation() {
        assert!(matches!(
            prepare::<u64>(MixedTransferPlaces::NONE),
            Err(MixedPlaybackError::QueueStorage(Refused::EmptyLayout))
        ));
        for places in [
            MixedTransferPlaces::NONE,
            MixedTransferPlaces::new(usize::MAX),
            MixedTransferPlaces::new(usize::MAX / 2),
        ] {
            let measured = allocation_counter::measure(|| {
                assert!(
                    Ring::<MixedTransferResult>::prepare(places, PreparedBytes::measured(u64::MAX))
                        .is_err()
                );
            });
            assert_eq!(measured.count_total, 0);
        }
        assert!(matches!(
            Ring::<()>::storage_quote(MixedTransferPlaces::new(1)),
            Err(Refused::EmptyLayout)
        ));
        let places = MixedTransferPlaces::new(17);
        let quote = Ring::<MixedTransferCommand>::storage_quote(places).unwrap();
        let measured = allocation_counter::measure(|| {
            assert!(matches!(
                Ring::<MixedTransferCommand>::prepare(
                    places,
                    PreparedBytes::measured(quote.construction_backing_bound().get() - 1)
                ),
                Err(Refused::Allowance { .. })
            ));
        });
        assert_eq!(measured.count_total, 0);
        let queue =
            Ring::<MixedTransferCommand>::prepare(places, quote.construction_backing_bound())
                .unwrap();
        quote.validate_unsplit(&queue).unwrap();
    }

    #[test]
    fn reservation_failure_and_spare_capacity_refuse_before_conversion_without_leaking() {
        let places = MixedTransferPlaces::new(17);
        let quote = Ring::<u64>::storage_quote(places).unwrap();
        let measured = allocation_counter::measure(|| {
            assert!(matches!(
                Ring::<u64>::prepare_with(
                    places,
                    quote.construction_backing_bound(),
                    |buffer, _| buffer.try_reserve_exact(usize::MAX)
                ),
                Err(Refused::Allocation)
            ));
        });
        assert_eq!(measured.count_total, 0);
        let measured = allocation_counter::measure(|| {
            assert!(matches!(
                Ring::<u64>::prepare_with(
                    places,
                    quote.construction_backing_bound(),
                    |buffer, n| buffer.try_reserve_exact(n + 1)
                ),
                Err(Refused::Capacity { .. })
            ));
        });
        assert_eq!(measured.count_total, 1);
        assert_eq!(measured.bytes_current, 0);
        let measured = allocation_counter::measure(|| {
            assert!(matches!(
                Ring::<u64>::prepare_with(
                    places,
                    quote.construction_backing_bound(),
                    |buffer, n| {
                        buffer.try_reserve_exact(n)?;
                        buffer.push(7);
                        Ok(())
                    }
                ),
                Err(Refused::Occupied { .. })
            ));
        });
        assert_eq!(measured.count_total, 1);
        assert_eq!(measured.bytes_current, 0);
        let queue = Ring::<u64>::prepare(places, quote.construction_backing_bound()).unwrap();
        quote.validate_unsplit(&queue).unwrap();
    }

    #[test]
    fn borrowed_validation_preserves_occupied_or_wrong_capacity_queues_and_split_fifo() {
        let places = MixedTransferPlaces::new(3);
        let quote = Ring::<u64>::storage_quote(places).unwrap();
        let mut queue = Ring::<u64>::prepare(places, quote.construction_backing_bound()).unwrap();
        queue.0.try_push(7).unwrap();
        assert!(matches!(
            quote.validate_unsplit(&queue),
            Err(Refused::Occupied { .. })
        ));
        assert_eq!(queue.0.try_pop(), Some(7));
        let other = Ring::<u64>::storage_quote(MixedTransferPlaces::new(4)).unwrap();
        assert!(matches!(
            other.validate_unsplit(&queue),
            Err(Refused::Capacity { .. })
        ));
        let underpriced = Ring::<u8>::storage_quote(places).unwrap();
        assert!(matches!(
            underpriced.validate_unsplit(&queue),
            Err(Refused::Backing { .. })
        ));
        quote.validate_unsplit(&queue).unwrap();
        let (mut producer, mut consumer) = queue.split();
        assert!(matches!(
            underpriced.validate_split::<u64, Ring<u64>>(&producer, &consumer),
            Err(Refused::Backing { .. })
        ));
        assert!(matches!(
            other.validate_split::<u64, Ring<u64>>(&producer, &consumer),
            Err(Refused::Capacity { .. })
        ));
        let measured = allocation_counter::measure(|| {
            for round in 0..32_u64 {
                for offset in 0..3_u64 {
                    producer.try_push(round * 3 + offset).unwrap();
                }
                assert_eq!(producer.try_push(u64::MAX), Err(u64::MAX));
                for offset in 0..3_u64 {
                    assert_eq!(consumer.try_pop(), Some(round * 3 + offset));
                }
                assert_eq!(consumer.try_pop(), None);
            }
        });
        assert_eq!(measured.count_total, 0);
        assert_eq!(measured.count_current, 0);
    }
}
