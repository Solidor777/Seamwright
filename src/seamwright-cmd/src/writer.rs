// SPDX-License-Identifier: GPL-3.0-only
//! A thread that runs file-writing jobs one at a time, in the order they came, so that two writes
//! of one file never cross.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

/// The name of the writer's thread.
const THREAD_NAME: &str = "seamwright-writer";

/// One job: it does its work on the writer's thread and returns what the sender is told.
type Job<T> = Box<dyn FnOnce() -> T + Send>;

/// Runs jobs on a thread of its own, in the order they were submitted, and keeps what they
/// return until the sender asks. Dropping the writer runs the jobs still queued, then ends the
/// thread.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::BackgroundWriter;
///
/// let mut writer = BackgroundWriter::new();
/// writer.submit(|| 1);
/// writer.submit(|| 2);
/// assert_eq!(writer.wait(), [1, 2]);
/// ```
pub struct BackgroundWriter<T> {
    /// The queue to the thread; `None` once the writer is being dropped.
    jobs: Option<Sender<Job<T>>>,
    /// What the finished jobs returned.
    results: Receiver<T>,
    /// The number of submitted jobs whose result has not been taken.
    pending: usize,
    /// The thread, until it is joined.
    thread: Option<JoinHandle<()>>,
}

impl<T: Send + 'static> Default for BackgroundWriter<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Send + 'static> BackgroundWriter<T> {
    /// A writer with its thread started and nothing queued.
    ///
    /// # Panics
    ///
    /// Panics when the operating system cannot start the thread.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::BackgroundWriter;
    ///
    /// let mut writer = BackgroundWriter::<()>::new();
    /// assert!(!writer.is_busy());
    /// ```
    pub fn new() -> Self {
        let (jobs, queue) = mpsc::channel::<Job<T>>();
        let (done, results) = mpsc::channel();
        let thread = thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || {
                for job in queue {
                    // The receiver is gone only while the writer is dropped, which still runs
                    // the jobs left in the queue.
                    if done.send(job()).is_err() {
                        tracing::debug!("a write finished after its writer stopped listening");
                    }
                }
            })
            .expect("the operating system starts the writer thread");
        BackgroundWriter {
            jobs: Some(jobs),
            results,
            pending: 0,
            thread: Some(thread),
        }
    }

    /// Queues `job` behind the jobs already queued.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::BackgroundWriter;
    ///
    /// let mut writer = BackgroundWriter::new();
    /// writer.submit(|| "written");
    /// assert_eq!(writer.wait(), ["written"]);
    /// ```
    pub fn submit(&mut self, job: impl FnOnce() -> T + Send + 'static) {
        let sent = self
            .jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send(Box::new(job)).is_ok());
        if sent {
            self.pending += 1;
        } else {
            tracing::error!("the writer thread has stopped; a write is lost");
        }
    }

    /// Whether a submitted job has a result that has not been taken.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::BackgroundWriter;
    ///
    /// let mut writer = BackgroundWriter::new();
    /// writer.submit(|| ());
    /// assert!(writer.is_busy());
    /// writer.wait();
    /// assert!(!writer.is_busy());
    /// ```
    pub fn is_busy(&self) -> bool {
        self.pending > 0
    }

    /// The results of the jobs that have finished, without waiting.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::BackgroundWriter;
    ///
    /// let mut writer = BackgroundWriter::<u8>::new();
    /// assert!(writer.finished().is_empty());
    /// ```
    pub fn finished(&mut self) -> Vec<T> {
        let results: Vec<T> = self.results.try_iter().collect();
        self.pending -= results.len();
        results
    }

    /// Waits for every queued job and returns the results not yet taken.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::BackgroundWriter;
    ///
    /// let mut writer = BackgroundWriter::new();
    /// writer.submit(|| 3);
    /// assert_eq!(writer.wait(), [3]);
    /// ```
    pub fn wait(&mut self) -> Vec<T> {
        let mut results = Vec::with_capacity(self.pending);
        while results.len() < self.pending {
            // An error means the thread ended by a panic in a job, so no more results come.
            let Ok(result) = self.results.recv() else {
                tracing::error!("the writer thread stopped before it finished its writes");
                break;
            };
            results.push(result);
        }
        self.pending = 0;
        results
    }
}

impl<T> Drop for BackgroundWriter<T> {
    fn drop(&mut self) {
        // Closing the queue ends the thread after the last job in it.
        self.jobs = None;
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::error!("the writer thread ended by a panic");
        }
    }
}
