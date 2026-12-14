# Threading: design

## Intent

The owner's words:

- "There should be a separate render thread. And rendering should be multi threaded, as should the entire program. I would imagine the program has a certain number of frames per second. That's 1 frame. Within that frame we have a certain amount of time spent rendering, solving physics, updating the interface, etc."
- "I would imagine the way we would do multi threading is by breaking up operations into tasks where possible, and then distributing tasks amoung workers. For example, in the render part of the frame, we would send tasks to all the workers to calculate each particle's physics forces, etc."
- "Determine whether it is worthwhile to switch to ECS. It might make multi threading easier. We are likely to have very few objects, but a piece object will have a lot of particles within it." and "I care about the best long term decision, since this program isn't released yet."
- "If frames ever get below 60fps on an otherwise idle machine, that's a red flag to investigate."
- "You can design and approve the multi threading design since its not my specialty."

The owner approved no part of this document. The session wrote and approved it under the last sentence above. "Decisions for the owner" at the end lists what to overrule.

## What the program does today

This section describes the program before any part of this design was built.

Read from the code:

- Threads: the window thread (events, the interface pass, every document edit, painting), one simulation thread for each document with a run on (`Worker::start`, named `seamwright-sim`), the remote-control server's thread (crate `seamwright-mcp`), and a thread for an open file picker. No thread pool.
- The simulation thread owns its `Solver`. It gets its input once at start and publishes an `Arc<Snapshot>` after each step. No thread but the window thread touches a document.
- A solver step runs on one thread. One `Solver` holds every piece: flat arrays of positions, velocities and masses over all vertices, one sparse matrix of 3 by 3 blocks with a fixed pattern, one linear solve for each Newton iteration.
- The toolkit runs the interface pass, the upload of draw data, the wait for the next screen image, the draw calls and the present as one call on the window thread.
- Each new snapshot is copied and turned into vertex data on the window thread: `ClothLayer::build` in the interface pass, then `View3dRenderer::upload` in the paint callback's `prepare`. A camera change also rebuilds and uploads the whole 3D scene.
- Meshing a piece, starting a run, stopping a run and saving a project all run on the window thread.

Measured, release build with the profile feature, one run each, development machine (24 logical processors), frame cap 60. The small scene is a 500 mm square piece (798 vertices) falling on a cube; the large scene is a 1,500 mm square piece (6,780 vertices). Other programs used the machine during these runs, so the times are high (up to threefold inside the linear solve); the record at the end of this document holds the times taken with the two builds run in turn, and those replace these.

| Mean time | Small scene | Large scene |
|---|---|---|
| Window thread, work in a frame (median) | 1.52 ms | 1.46 ms |
| Solver step | 32.1 ms | 162.9 ms |
| In a step: building the equations (`assemble`), each of about two a step | 9.66 ms | 46.3 ms |
| in it: membrane | 8.04 ms | 34.0 ms |
| in it: bending | 1.37 ms | 10.7 ms |
| in it: inertia and contact | 0.14 ms | 0.74 ms |
| In a step: the linear solve, each of about two a step | 5.75 ms | 30.8 ms |
| In a step: the line search, each of about two a step | 0.58 ms | 2.84 ms |
| Turning a snapshot into vertex data (`upload`), on frames that do it | 0.10 ms | 1.14 ms |

A run asks for 240 steps a second. At 163 ms a step the large scene ran about forty times slower than real time; the record's 148 to 149 ms a step makes it about 36 times.

Window-thread frames over 16.7 ms in the large scene, from our own work: saving the project 186 ms; stopping the run 33 ms (meshing 10 ms of it); starting the run 20 ms (meshing 10 ms of it); the first 3D frame with the piece 17 ms (meshing 10 ms of it).

The large scene, for every threshold in this document, is the 1,500 mm square piece on the cube at the default particle distance, profiled with no other build or test running.

So: the window thread is idle for nine tenths of a frame; the solver is where the time is; and what stalls the window is work that grows with the number of particles (meshing, saving, and at larger sizes the vertex data).

## Goals

1. A solver step uses the machine's processors.
2. A step's result does not depend on the number of workers or on timing. Splitting work into tasks changes no number: each step that only splits work gives the results the program gives today, bit for bit.
3. No window frame takes over 16.7 ms from our own work in the large scene (the owner's rule), and work that a profile shows costing the window thread more than 1 ms in that scene because of the cloth's size moves off it.
4. A render thread prepares everything the 3D view draws.
5. One way to split work into tasks, used by every part of the program and open to mods.
6. A profile shows the result: scopes on the simulation thread and the render thread, as today.

## Non-goals

- The GPU solver and cloth self-collision (their own milestone).
- Another solver method or integrator. The one change that moves numbers is the conditional preconditioner under "The linear solve".
- Presenting from the render thread. See "The render thread".

## Anti-goals

- A result that changes from run to run, or with the number of processors.
- A lock held across a solver step, a frame or a file write.
- A document read or written by any thread but the window thread.

## The entity-component question

No switch. The document keeps its model.

- An entity-component library runs systems side by side over many entities. Its unit of parallel work is the entity. This program has few objects (12 kinds; tens to hundreds of objects in a project) and the particles are inside one object. Read in the libraries' own documentation: nothing in them splits work inside one entity's data.
- The particles already sit in flat arrays, one array a field, in the solver (`Solver::x`, `v`, `mass`). That is the layout such a library would give, in the one place where it pays.
- The document model carries things a library would not: ids that survive undo, redo and saving (the library read warns against saving its ids, and its editor's undo breaks references between entities); kinds that a mod registers as data, with the property panel and the file format generated from the schema; one undo step for each command. About 50 files outside the document crate read the object API. All of that would be rebuilt for no parallel gain.
- One thing the question did turn up: the stored cloth keeps its positions as a list of boxed values (`Value::List` of `Value::Point3`), copied out on every read. That is a storage cost, not a threading one. It is listed under "Decisions for the owner".

## Threads

| Thread | Owns | Does not |
|---|---|---|
| Window | events, the interface pass, the session and its documents, commands, the toolkit's painting and present | wait for a solver step, a mesh, a save or vertex data |
| Simulation (one for each document with a run on; exists) | its `Solver`; drives the steps | touch a document |
| Render (new, one) | the 3D view's vertex data and the GPU buffers that hold it | touch a document; present |
| Task workers (new, a pool) | nothing | block on a lock, a file or another thread |
| Jobs (new: meshing, saving) | their input, handed over whole | touch a document |

Data crosses between threads in one direction at a time, as a whole value behind an `Arc` or through a channel: a scene to the render thread, a snapshot from the simulation thread, a finished mesh or a save result back to the window thread. The window thread picks results up at the start of a frame.

## Tasks

- Library: `rayon` (MIT or Apache-2.0), its global pool, with its default number of threads (the machine's logical processors). A loop is split with its slices' parallel iterators or `join`.
- Weighed and dropped: a thread for each loop (`std::thread::scope` starts operating-system threads on every call; a step would pay for that hundreds of times a second); a task pool of our own on work-stealing queues (rebuilds the library); the task pool of a game engine (built on futures; its own project tracks it as slower than `rayon`).
- No crate of our own around it. A crate that needs tasks lists `rayon`. The interface crates and the engine crates may all use it.
- One pool for the whole program. A task is short (a chunk of a loop), so a loop asked for by the render thread waits at most for the chunks in flight of a solver loop. No second pool, and no pool passed through the solver's interface.
- The rule every parallel loop follows:
  1. Each task writes only slots that belong to its own items (one slot for each triangle, each row, each vertex).
  2. Whatever is added together is added afterwards, by one thread, in the order of the items.
  This makes a result the same for any number of workers, and the same as the loop gives on one thread. It is an invariant of the architecture, stated there, and each parallel loop has a test that runs it in pools of one, two and seven threads and compares the results bit for bit.
- A task never takes a lock that the thread waiting for it holds, never reads a file, and never waits for another task except through the library's own `join` and scopes.
- A parallel loop is one scope on the thread that asked for it. Code that runs in a task opens no scope: a profile then shows what a step or a frame waited for, and its size does not grow with the number of workers.

## The solver step

### Building the equations

- When a `Solver` is built, each triangle, hinge and cloth pin gets the positions of its blocks in the matrix (the pattern is fixed for the life of a `Solver`). Adding an element's blocks then needs no search. Today every off-diagonal block is found by a binary search (`BlockMatrix::add`): three for a triangle, six for a hinge.
- Membrane: the per-triangle work (`Membrane::gradient`, `Membrane::projected_hessian`) reads only its triangle's corners. It runs in tasks, each triangle writing its own slot of a buffer the solver keeps. One thread then adds the slots into the gradient and the matrix in triangle order, which is the order of today's loop, so every sum has the same terms in the same order and the result is the same bit for bit. The adding is measured as its own scope. If it is more than a fifth of `assemble` in the large scene, it is done by destination in tasks: each row of the gradient and each block of the matrix adds its own contributions in today's order, from a list made when the `Solver` is built.
- Bending: a hinge's blocks are constants and its gradient is four multiplications. It stays on one thread, with the stored block positions.
- Inertia, contact, pins, grab: one thread, as today (0.74 ms of 80 in the large scene).
- The energy of the line search stays on one thread. Its membrane and hinge energies were built in tasks into a buffer that one thread added in today's order, measured without a gain in either scene, and taken out (the record has the numbers).
- Every sum over vertices or elements stays on one thread, in today's order: the dot products and norms of the linear solve, the sums of the line search, the kinetic energy. A loop that writes one slot for each item (the vector updates of the linear solve, the prediction) may run in tasks when a profile shows it is worth it.

### The linear solve

- Preconditioned conjugate gradients, with a block symmetric Gauss-Seidel preconditioner (`linear::pcg`, `SymmetricGaussSeidel`).
- The matrix-vector product stays the loop over the stored pairs on one thread. A product row by row (each row adding its diagonal block, then its lower neighbours by ascending column, then its upper neighbours by ascending column) gives the same bits and its rows can run in tasks; it was built and measured, and it is slower on the small scene and no faster on the large one (the record has the numbers), so it is not kept. The row lists are built once for a `Solver`; the preconditioner copies the blocks into their order on each solve.
- The preconditioner's two sweeps are a chain: a row needs the rows before it that it touches. Rows can run side by side only in levels (a row's level is one more than the highest level among the rows it needs). The same numbers come out. Whether it pays depends on how many rows a level holds, which depends on the mesher's vertex order and is not known.
  - Measured first: the time of the product, the sweeps and the set-up inside `linear.solve`, the number of conjugate gradient iterations, and the number and width of the levels, in both scenes.
  - Built only if the levels of the large scene hold 256 rows or more on average. Otherwise the sweeps stay on one thread and the numbers go in the record.
- If the levels are too thin and the sweeps then take more than a quarter of a step in the large scene: a Gauss-Seidel preconditioner over a colouring of the vertices (Saad 2003, section 12.4, multicolouring). Rows of one colour do not touch each other, so a colour runs in tasks, and the result still does not depend on the number of workers. It is a different preconditioner: every solve takes another path and results move within the solver's tolerance. It is its own step and its own commit, kept only if every solver test passes unchanged and the large scene's step is at least a fifth faster with it. If it is not kept, the commit is reverted and the numbers go in the record and on the roadmap beside the GPU solver's method choice.

### What stays

- One simulation thread for each document with a run on. It asks for the parallel loops and waits for them.
- Every solver test, unchanged.

## The render thread

One thread, named `seamwright-render`, started with the window when a GPU is there.

- It owns the 3D view's vertex data: it turns a scene into vertex and index data (in tasks, by piece and by chunk of vertices; the record, "The cloth vertex loop in tasks", says why this runs on the one thread) and writes it into GPU buffers of its own through clones of the toolkit's `wgpu` device and queue (both are made to be shared between threads; read in `wgpu`).
- The window thread hands it a scene through a slot that holds one value: a newer scene replaces one not yet taken. The render thread publishes each finished set of buffers through a slot of the same kind and asks the window for a repaint.
- The paint callback takes the newest finished set and draws from it. It does no work that grows with the scene.
- A set of buffers is written again only when nothing else holds it.
- The scene is handed over in parts, each with its own change counter: the cloth of each piece (changes with every snapshot), the solids (change with the document), and the small things that follow the camera and the pointer (gizmo, highlight, pin lines). The small things stay on the window thread and are uploaded there as today, so they never lag the camera. A camera change alone uploads no cloth and no solid.
- A snapshot's positions reach the render thread behind the `Arc` the simulation thread published; the window thread copies none of them. A piece's triangles are uploaded when its mesh changes, its positions and normals with each snapshot.
- The cloth on screen can be one frame older than the newest snapshot, or more when preparing takes longer than a frame. The interface never waits for it.
- Without a GPU (the window tests, a machine with none) there is no render thread, as there is no GPU drawing today.

Weighed:

1. This design (chosen): the render thread prepares; the toolkit's window thread draws and presents.
2. A render thread that also draws and presents, with our own window loop in place of the toolkit's. Not chosen now:
   - Measured: the window thread works 1.5 ms of a 16.7 ms frame and waits for the rest. Presenting elsewhere would take about 0.4 ms off it.
   - Read: the toolkit paints inside its event handler in one call, with state it shares through single-thread pointers. Presenting elsewhere means replacing its window loop: window creation, input, text input methods, the clipboard, accessibility, screenshots for the control layer, repaint timing, hidden windows, a lost surface.
   - That code runs only in a real window. The window tests do not run the toolkit's loop and CI has no display, so macOS and Linux would ship it unverified. Read in the `wgpu` documentation: parts of its macOS backend must run on the main thread.
   - What grows with the cloth is the preparing, and the chosen design moves that.
   - The hand-over built here (scene parts in, finished buffers out) is the one such a thread would use. Nothing built here is thrown away if the owner asks for it.
3. Tasks only, no render thread: each new scene starts a task. Dropped: two scenes in flight can finish out of order, and the buffers would need a lock.

## Work that leaves the window thread

The rule: the window thread starts a job, goes on drawing, and picks the result up at the start of a later frame.

- Meshing a piece: a job on its own thread from a small set kept for jobs. The 3D view draws a piece that has no mesh yet without cloth until the mesh arrives. The view and the run control share one mesh cache (today the run control meshes again with an empty cache at every start and stop).
- Starting a run: the simulation thread builds its own `Solver` from the scene it is given.
- Stopping a run: today `Worker::stop` joins the thread, so the window thread waits for the step in flight, and `SimControl` holds its state lock meanwhile. Changed: the window thread asks the simulation thread to stop and takes the newest published snapshot as the run's result; the step in flight is thrown away. The thread goes on a list of ending threads and is joined once it has ended, at the start of a later frame, where a panic of it is passed on as today. An ending thread has no link to the document or to a newer run, so the document may be edited and a new run started at once.
- Writing the run's result into the document on stop, and copying a document for a save, both walk the stored cloth, a list of boxed values. They stay on the window thread: only that thread may touch a document. The first step of this part puts scopes inside save, stop and start so a profile names their parts. If the walk alone breaks goal 3 in the large scene, that is reported to the owner with the numbers, because the cure is the storage change listed under "Decisions for the owner", not a thread.
- Saving: the window thread takes the document as it is (a copy) and a job writes it: encode, compress, write to a temporary file, rename. The document counts as saved at that revision when the job reports back. A save asked for while one runs starts when it ends. Quit, and anything else that needs the file, waits for the job. A failed save is reported as today's is.

The details of saving and of stopping a run need the save path and the pending edit read first; they are the first step of that part's plan.

## Order of work

Three parts, each with its own plan, each leaving the program working:

1. The solver step (tasks, building the equations, the linear solve). The measured gain is here.
2. The render thread.
3. Work that leaves the window thread (meshing, run start and stop, saving).

Each part ends with a profile of both scenes, and the numbers go into this document's record.

## What is left to the builder

- Buffer and type names, chunk sizes (measured, not guessed), where the stored block positions live.
- How a set of GPU buffers is recycled.
- The tests' scenes.

## Decisions for the owner

Made without the owner, under the delegation quoted above:

1. No entity-component library.
2. A new dependency, `rayon`, for every crate that splits work.
3. The render thread prepares and uploads; the toolkit's window thread draws and presents. Option 2 under "The render thread" is the other reading of "a separate render thread".
4. Splitting the solver's work changes no number. A preconditioner over a colouring is built only if the measurements under "The linear solve" call for it, and kept only if the solver tests pass unchanged.
5. Worker threads open no profile scopes.
6. A new invariant in the architecture document: a parallel loop's result does not depend on the number of workers.

Raised, not decided: the stored cloth's positions are a list of boxed values. A typed array in the document would save the copies made on each read and most of the 186 ms of a save. It changes the file format and the value model.

## Record

### The scenes and the machine

Development machine, 24 logical processors. Release build with the feature `profile`, frame cap 60, Normal mode (two Newton iterations a step). Each scene is one square piece 400 mm above the default cube, particle distance 20 mm, with Simulate on.

| | Small scene | Large scene |
|---|---|---|
| Side of the square | 500 mm | 1,500 mm |
| Vertices (read from the stored cloth) | 798 | 6,780 |
| Triangles (read from the stored cloth) | 1,494 | 13,258 |

### How two builds are compared

A first table of means stood here, taken from one run of each scene while another program used several processors. Its times were up to three times too high (`linear.multiply` 0.717 ms a call in the large scene against 0.24 ms on the same code later) and it is withdrawn. Times in this record are taken this way:

- The two builds run in turn (before, after, before, after), three runs of each scene for each build.
- Beside each run stands the processor time other programs used during it: the system's busy time less the program's own, divided by the length of the run.
- Times are sums over the same steps from the start of the run, read from the spans of the profile: all 645 steps of the small scene, which settles after 645 steps in every run, and the first 150 steps of the large scene. A step costs more once the cloth has wrinkled, so means over runs of different step counts are not like for like.
- Equal counts of inner calls in both builds (Newton iterations, conjugate gradient iterations, energy evaluations) show the builds followed the same path. They are equal in every pair of runs below.
- A run that does not reach the step count in its time is left out and named.

### Before the solver work

The code is the solver as it stood, with the membrane assembly split into a compute loop and an add loop on one thread and the new scopes inside `linear.solve`. Its times are the "before" columns of the next section. With other programs using about one processor, three runs gave 9,820 to 9,980 ms for the 645 steps of the small scene and 22,495 to 22,583 ms for the first 150 steps of the large scene; with six to ten processors used by other programs, 10,467 to 10,645 ms and 22,224 to 22,388 ms. This code runs on one thread, and between these two loads its times moved by less than a tenth.

Window frames over 16.7 ms from the program's own work, one run: saving 196 ms; stopping the run 144 ms (its meshing 16 ms); starting the run 21 ms (its meshing 10 ms); the first frame of the 3D view with the piece 17 ms (its meshing 10 ms).

Sweep levels, measured by a test that is not kept, on a square meshed by the solver tests' `rectangle` fixture at 20 mm (787 and 6,812 vertices; the program's own sampling of the outline gives the 798 and 6,780 above):

| | 500 mm | 1,500 mm |
|---|---|---|
| Levels, forward and backward | 125 | 324 |
| Rows a level, mean | 6.3 | 21.0 |
| Widest level, forward | 57 | 656 |
| Widest level, backward | 53 | 495 |

### After the loops moved into tasks

What runs in tasks: the membrane terms of the assembly, and the membrane and hinge energies of the line search. The block positions of every element are found once when the solver is built.

Task sizes. Three runs for each size, other programs using two to four and a half processors. Means in milliseconds over whole runs of unequal step counts, so they rank the sizes and are not compared with other tables.

| Constant and its scope | Size | Small scene | Large scene |
|---|---|---|---|
| `MEMBRANES_PER_TASK`, mean of `membrane.compute` | 64 | 2.77 to 3.05 | 6.2 to 9.7 |
| | 256 | 1.77 to 1.89 | 5.4 to 6.8 |
| | 1,024 | 4.04 to 4.13 | 7.5 to 8.1 |
| `ELEMENTS_PER_TASK`, mean of `energy` | 256 | 0.49 to 0.55 | 1.27 to 2.87 |
| | 1,024 | 0.30 to 0.32 | 0.96 to 1.28 |
| | 4,096 | 0.14 | 1.19 to 1.32 |

Chosen: `MEMBRANES_PER_TASK` 256 and `ELEMENTS_PER_TASK` 4,096. A loop splits only while half of it holds at least the task size, so at 4,096 the energy loops of the small scene run on the calling thread.

The matrix product stays on one thread. The product row by row in tasks (1,024 rows a task) against the loop over stored pairs, sums in milliseconds over the same steps, other programs using about one processor: 1,604 to 1,870 against 1,272 in the small scene (slower), 2,346 to 3,015 against 2,499 to 2,532 in the large scene (no gain). On a square of 3,000 mm (about four times the vertices) two runs of each form, with six to nine processors used by other programs, do not settle it: the shortest single product took 0.49 to 0.54 ms in tasks against 0.70 to 1.12 ms on one thread. Unverified: whether tasks pay for the product on cloth of that size.

Before and after, sums in milliseconds over the same steps; calls in brackets, small and large scene. Other programs used 5.6 to 10 processors during these runs. Left out: one "before" run of the small scene (614 steps in its time), one "before" run of the large scene (142 steps) and one "after" run of the large scene (85 steps). Two or three runs stand behind each cell; a range is given where they differ.

| Scope | Small, before | Small, after | Large, before | Large, after |
|---|---|---|---|---|
| `solver.step` (645 and 150) | 10,467 to 10,645 | 5,387 to 6,686 | 22,224 to 22,388 | 11,752 to 14,947 |
| `assemble` (1,117 and 300) | 6,294 to 6,331 | 1,764 to 2,576 | 13,491 to 13,547 | 2,998 to 4,020 |
| `membrane.compute` (1,117 and 300) | 4,851 to 4,862 | 1,312 to 2,007 | 9,319 to 9,407 | 1,505 to 2,169 |
| `membrane.add` (1,117 and 300) | 464 to 497 | 98 to 156 | 1,217 to 1,269 | 409 to 501 |
| `assemble.bending` (1,117 and 300) | 796 to 802 | 229 to 270 | 2,466 to 2,518 | 710 to 951 |
| `assemble.inertia_contact` (1,117 and 300) | 90 to 91 | 79 to 86 | 195 to 215 | 190 to 204 |
| `linear.solve` (1,117 and 300) | 3,573 to 3,707 | 3,117 to 3,527 | 7,572 to 7,681 | 7,621 to 9,552 |
| `linear.setup` (1,117 and 300) | 223 to 246 | 110 to 157 | 557 to 576 | 433 to 523 |
| `linear.multiply` (53,307 and 10,301) | 1,303 to 1,338 | 1,196 to 1,315 | 2,427 to 2,429 | 2,421 to 3,003 |
| `linear.precondition` (53,307 and 10,301) | 1,755 to 1,833 | 1,550 to 1,764 | 4,013 to 4,133 | 4,191 to 5,380 |
| `line_search` (1,117 and 300) | 360 to 371 | 316 to 379 | 793 to 808 | 756 to 979 |
| `energy` (2,346 and 669) | 350 to 363 | 312 to 373 | 778 to 791 | 743 to 964 |

Read from these numbers:

- A step of the small scene takes 16.2 to 16.5 ms before and 8.4 to 10.4 ms after; of the large scene 148 to 149 ms before and 78 to 100 ms after. Real time at 1/240 s needs 4.17 ms.
- The gain is in the assembly: the membrane terms in tasks and the stored block positions. The linear solve is unchanged and is now the larger half of a step.
- The energies in tasks show no gain at these sizes: the small scene runs them on the calling thread, and the large scene's 743 to 964 ms stands against 778 to 791 ms.
- The build with loops in tasks moves with the load of the machine, the one-thread build does not: the "after" runs of one scene differ by up to a quarter.
- Adding by destination: `membrane.add` is 0.125 and 0.136 of `assemble` in the large scene (0.090 and 0.094 before), below 1/5: not built.
- Sweeps by levels: the large scene's levels hold 21.0 rows on average, forward and backward, below 256: not built.

### Preconditioner over a colouring

The condition held: the sweeps by levels are not built, and after the loops moved into tasks `linear.precondition` is 0.357 and 0.360 of `solver.step` in the large scene (0.181 and 0.185 before), above 1/4. The preconditioner was built in a commit of its own: a greedy colouring in row order, built once with the solver, and the two sweeps taken colour by colour with the rows of a colour in tasks (256 rows a task). Every solver test passed with it. The tests that pinned the sweeps in row order, and the one that read the row lists it replaced, were exchanged for tests of the colouring.

Three builds ran in turn on the large scene, three runs each: the sweeps in row order, the colour sweeps in tasks, and the colour sweeps with the task size set so high that they run on one thread. Other programs used 9.5 to 10.3 processors, and no run reached 150 steps in its time, so the sums are over the first 70 steps. One run in row order reached 32 steps and is left out.

| First 70 steps of the large scene | Row order | Colours, in tasks | Colours, one thread |
|---|---|---|---|
| `solver.step`, ms | 9,524 and 11,545 | 20,021 to 26,159 | 10,639 to 15,702 |
| `linear.precondition`, ms | 2,480 and 3,230 | 13,733 to 20,009 | 3,489 to 5,170 |
| Calls of `linear.precondition` | 2,362 | 2,279 | 2,279 |
| Conjugate gradient iterations a solve | 16.9 | 16.3 | 16.3 |
| Shortest single call in a run, ms | 0.33 to 0.40 | 0.76 to 0.92 | 0.51 to 0.54 |

In the small scene the shortest single call is 0.026 ms in row order and 0.039 ms over the colours.

The rule was to keep it only if the large scene's step is at least a fifth faster. It is slower: a solve needs about 4 percent fewer iterations, but one call costs half again as much on one thread and more than twice as much in tasks, at its shortest and on a loaded machine alike. Inferred, not measured: the rows of a colour lie spread over the whole vector, so a sweep no longer walks memory in order, and a call hands work to the pool twice for each colour for a few tens of microseconds of work. Reverted. The roadmap carries a line to weigh the method again with the GPU solver, where rows of a colour run side by side at no such cost.

### After the solver work

The code at the end of this part is the code of the "after" columns under "After the loops moved into tasks" with two differences: the preconditioner over a colouring is reverted, and the membrane and hinge energies of the line search are plain loops on one thread again. The energies in tasks showed no gain in either scene (the `energy` row of that table), and a loop stays in tasks only when a profile shows a gain; the plain loops are the ones the "before" columns ran. The runs of that table were not repeated after the energies went back. What runs in tasks at the end of this part is the membrane terms of the assembly.

The release timing check on a piece of 637 vertices (`normal_mode_steps_at_least_twice_as_fast_as_fitting`, best of three, other programs using about ten processors) reads 5.0 ms for a Normal step and 12.1 ms for a Fitting step at the final code; the simulation skill recorded 8.3 ms and 17.3 ms before this part.

Open after this part:

- A step of the small scene takes 8.4 to 10.4 ms and real time needs 4.17 ms; the linear solve is the larger half of a step and runs on one thread.
- Unverified: whether tasks pay for the matrix product, the sweeps or the line-search energies on cloth of 27,000 vertices and more.
- The loops in tasks slow down with the machine's load far more than the one-thread code does: two of nine large-scene runs of builds with loops in tasks fell behind their neighbours by half or more.

### Before the render thread

The build is the release build with the feature `profile` at the final code of the solver part, with scopes added inside the cloth build of the 3D view and inside the upload; nothing else differs. Three runs of each scene, small and large in turn. Each column is one run; a scope's cell is its sum in milliseconds and its number of calls, over the span from the start of the first solver step to the end of the 645th (small scene) or the 150th (large scene).

Small scene:

| Sum in ms and calls | Run 1 | Run 2 | Run 3 |
|---|---|---|---|
| Other programs, processors | 8.31 | 9.68 | 7.88 |
| Length of the span, s | 6.79 | 7.43 | 5.67 |
| Frames | 407 | 445 | 340 |
| Window thread, median work in a frame | 1.68 | 1.59 | 1.58 |
| Frames over 16.7 ms | 0 | 0 | 0 |
| `interface` | 403.9 / 407 | 344.7 / 445 | 265.2 / 340 |
| `view3d.scene` | 29.5 / 407 | 25.2 / 445 | 20.8 / 340 |
| `view3d.cloth_build` | 28.6 / 401 | 24.5 / 425 | 20.3 / 339 |
| `view3d.geometry` | 7.9 / 401 | 7.0 / 425 | 5.7 / 339 |
| `sim.piece_cloths` | 13.4 / 401 | 11.4 / 425 | 9.3 / 339 |
| `view3d.cloth_lists` | 6.2 / 401 | 4.9 / 425 | 4.4 / 339 |
| `view3d.pin_places` | 0.4 / 401 | 0.4 / 425 | 0.3 / 339 |
| `view3d.prepare` | 49.0 / 407 | 48.5 / 445 | 39.6 / 341 |
| `upload` | 44.2 / 401 | 43.8 / 425 | 35.9 / 339 |
| `upload.meshes` | 1.1 / 401 | 1.1 / 425 | 0.9 / 339 |
| `upload.normals` | 4.7 / 401 | 4.6 / 425 | 3.6 / 339 |
| `upload.bytes` | 18.5 / 401 | 17.3 / 425 | 15.2 / 339 |
| `upload.write` | 19.4 / 401 | 20.3 / 425 | 15.9 / 339 |
| the wait for the next screen image | 15.4 / 407 | 14.5 / 445 | 10.8 / 341 |
| `solver.step` | 6788.5 / 645 | 7422.1 / 645 | 5662.8 / 645 |

Large scene:

| Sum in ms and calls | Run 1 | Run 2 | Run 3 |
|---|---|---|---|
| Other programs, processors | 7.50 | 7.82 | 7.78 |
| Length of the span, s | 12.62 | 14.40 | 12.73 |
| Frames | 758 | 865 | 765 |
| Window thread, median work in a frame | 1.34 | 1.45 | 1.42 |
| Frames over 16.7 ms | 0 | 0 | 0 |
| `interface` | 578.8 / 758 | 655.3 / 865 | 578.0 / 765 |
| `view3d.scene` | 44.1 / 758 | 44.0 / 865 | 43.6 / 765 |
| `view3d.cloth_build` | 43.4 / 150 | 43.3 / 150 | 43.0 / 150 |
| `view3d.geometry` | 2.5 / 150 | 2.5 / 150 | 2.6 / 150 |
| `sim.piece_cloths` | 26.1 / 150 | 25.9 / 150 | 26.2 / 150 |
| `view3d.cloth_lists` | 14.3 / 150 | 14.3 / 150 | 13.7 / 150 |
| `view3d.pin_places` | 0.2 / 150 | 0.2 / 150 | 0.2 / 150 |
| `view3d.prepare` | 183.6 / 759 | 182.4 / 865 | 181.4 / 766 |
| `upload` | 173.2 / 150 | 171.4 / 150 | 172.0 / 150 |
| `upload.meshes` | 0.4 / 150 | 0.4 / 150 | 0.4 / 150 |
| `upload.normals` | 13.9 / 150 | 13.6 / 150 | 12.4 / 150 |
| `upload.bytes` | 85.2 / 150 | 81.2 / 150 | 82.7 / 150 |
| `upload.write` | 66.5 / 150 | 68.5 / 150 | 69.8 / 150 |
| the wait for the next screen image | 24.9 / 759 | 29.0 / 865 | 25.7 / 766 |
| `solver.step` | 12618.3 / 150 | 14398.6 / 150 | 12722.8 / 150 |

- The window thread's cost of a new snapshot, `(sum(view3d.cloth_build) + sum(upload)) / calls(upload)`: 0.18, 0.16, 0.17 ms in the small scene and 1.44, 1.43, 1.43 ms in the large scene.
- In the large scene the upload is four fifths of that cost, and inside it the byte vectors and the writes into the buffers take nearly nine tenths; the cloth build is one fifth, three fifths of it reading the piece cloths out of the document.
- No frame of these spans passed 16.7 ms. The wait for the next screen image reads 0.03 ms a frame in these runs. What that wait depends on was not looked for.
- The solver steps of these runs are steps of the solver part's final code: 5.7 to 7.4 s for the 645 steps of the small scene (8.8 to 11.5 ms a step) and 12.6 to 14.4 s for the first 150 steps of the large scene (84 to 96 ms a step), with other programs using 7.5 to 9.7 processors.

### The cloth vertex loop in tasks

The render thread's cloth vertex loop was built in tasks and taken out again. The build in tasks computed the triangle normals and then the 28 bytes of each vertex with `rayon`'s parallel iterators, a vertex adding the normals of the triangles around it in a fixed order from a list built once per mesh, and prepared the cloths of a scene side by side. A test held its bytes equal in pools of one, two and seven threads. The words of "The render thread" that say the vertex data is made "in tasks, by piece and by chunk of vertices" are not built: by the rule of "Tasks", a loop stays in tasks only when a profile shows a gain, and none shows one.

Each cell is the mean of `cloth.vertices` in milliseconds a call over the span (the first 500 solver steps of the small scene, the first 130 of the large one), with the processor time other programs used during the run in brackets. In these runs the window drew about four frames a second (17 to 68 calls in a span; see "After the render thread" on the wait for the screen), so a mean rests on few calls.

Sizing, three runs of each size in turn:

| Fewest items a task | Small scene | Large scene |
|---|---|---|
| 256 | 2.241 (9.2), 0.387 (6.2), 4.038 (9.3) | 5.486 (8.8), 2.450 (6.5), 1.947 (9.1) |
| 1,024 | 0.063 (9.4), 0.064 (6.6), 0.068 (9.4) | 3.269 (8.8), 0.738 (5.2), 5.012 (8.3) |
| 4,096 | 0.064 (9.5), 0.061 (7.7), 0.079 (8.8) | 2.136 (8.5), 1.144 (7.1), left out |

The third large run at 4,096 reached 86 steps in its time and is left out. The lowest mean in the large scene is at 4,096, which was compared with one thread.

One thread against tasks of 4,096, the two builds in turn:

| | Small, run 1 | Small, run 2 | Small, run 3 | Large, run 1 | Large, run 2 | Large, run 3 |
|---|---|---|---|---|---|---|
| One thread, `cloth.vertices` ms a call | 0.038 (5.9) | 0.026 (6.0) | 0.023 (6.0) | 0.238 (7.8) | 0.228 (6.7) | 0.212 (5.7) |
| In tasks, `cloth.vertices` ms a call | 0.061 (6.1) | 0.062 (7.8) | 0.071 (6.8) | 1.195 (7.4) | 1.929 (7.0) | 0.646 (6.8) |
| One thread, fastest and median call | 0.019, 0.026 | 0.018, 0.027 | 0.019, 0.023 | 0.167, 0.223 | 0.155, 0.215 | 0.145, 0.205 |
| In tasks, fastest and median call | 0.051, 0.059 | 0.052, 0.058 | 0.064, 0.069 | 0.482, 0.690 | 0.512, 1.090 | 0.438, 0.572 |
| One thread, sum of `solver.step`, ms | 4,711 | 4,734 | 4,646 | 13,422 | 11,040 | 9,233 |
| In tasks, sum of `solver.step`, ms | 4,861 | 5,499 | 4,941 | 15,379 | 17,242 | 9,647 |

- In tasks the loop is slower in every pair: 0.064 against 0.029 ms a call in the small scene and 1.26 against 0.23 ms in the large scene (means of the three runs). The fastest call in tasks is slower than the median call on one thread in every run of both scenes.
- The solver steps are no faster beside the loop in tasks: the mean sum is 5,100 ms against a largest one-thread sum of 4,734 ms in the small scene, and 14,089 ms against 13,422 ms in the large scene.
- At 1,024 and 4,096 items the small scene's loops are not split (798 vertices and 1,494 triangles; a loop is split only when each half holds the fewest items), and a call still costs twice the one-thread call. Inferred, not separated by a measurement: the render thread is no pool thread, so each call hands its work to a pool thread and waits for it, and the pool's threads are busy with the solver's tasks while a run is on, which also fits the long calls of the large scene (nine tenths of its calls under 2.6 to 4.4 ms, the longest 4.9 to 8.6 ms). The build in tasks also gathers each vertex's triangles through a list where the one-thread loop adds each triangle to its three corners; the two costs were not measured apart.
- Kept: the vertex loop on one thread, the render thread's own. The crate does not depend on `rayon`.

### After the render thread

"Before" is the build of "Before the render thread"; "after" is the final code: the render thread with the vertex loop on one thread. The builds ran in turn; in pairs 4 and 5 of the large scene the after build ran first. Spans are the first 645 solver steps (small scene) and the first 150 (large scene). Two pairs are left out because a run did not reach its steps in its time: the small scene's second pair (497 steps before, 611 after) and a large pair whose before run reached 131 (its after run took 7,045 ms for 150 steps). `render.scene` and the scopes under it run on the render thread; the solver's on its own; the rest on the window thread.

Small scene:

| Sum in ms and calls | Before 1 | After 1 | Before 2 | After 2 |
|---|---|---|---|---|
| Other programs, processors | 6.91 | 5.37 | 10.32 | 7.22 |
| Length of the span, s | 5.58 | 5.60 | 3.71 | 3.39 |
| Frames | 21 | 21 | 223 | 203 |
| Window thread, median work in a frame, ms | 253.12 | 265.68 | 1.86 | 1.37 |
| Frames over 16.7 ms | 21 | 21 | 0 | 0 |
| `interface` | 22.8 / 21 | 15.6 / 21 | 211.9 / 223 | 148.9 / 203 |
| `view3d.scene` | 1.7 / 21 | 0.2 / 21 | 15.8 / 223 | 1.8 / 203 |
| `view3d.cloth_build` | 1.6 / 21 | 0.0 / 21 | 15.3 / 223 | 0.5 / 203 |
| `view3d.prepare` | 3.1 / 21 | 0.3 / 22 | 22.2 / 224 | 2.6 / 204 |
| `upload` (before only) | 2.8 / 21 | — | 19.4 / 223 | — |
| `upload.overlay` (after only) | — | 0.0 / 21 | — | 0.1 / 203 |
| `render.scene` | — | 1.7 / 21 | — | 12.0 / 203 |
| `render.solids` | — | 0.1 / 2 | — | 0.0 / 1 |
| `render.cloth` | — | 1.6 / 21 | — | 11.8 / 203 |
| `cloth.indices` | — | 0.1 / 21 | — | 0.0 / 203 |
| `cloth.vertices` | — | 0.6 / 21 | — | 3.6 / 203 |
| `cloth.write` | — | 0.9 / 21 | — | 8.1 / 203 |
| the wait for the next screen image | 5345.9 / 21 | 5753.4 / 22 | 8.5 / 224 | 7.3 / 204 |
| `solver.step` | 5558.6 / 645 | 5575.2 / 645 | 3643.9 / 645 | 3234.2 / 645 |

Large scene:

| Sum in ms and calls | Before 1 | After 1 | Before 2 | After 2 | Before 3 | After 3 | Before 4 | After 4 | Before 5 | After 5 |
|---|---|---|---|---|---|---|---|---|---|---|
| Other programs, processors | 6.38 | 8.73 | 7.67 | 9.63 | 7.65 | 7.87 | 13.44 | 12.31 | 10.34 | 10.30 |
| Length of the span, s | 11.49 | 23.19 | 7.06 | 20.20 | 17.73 | 14.28 | 9.52 | 20.65 | 7.51 | 7.30 |
| Frames | 44 | 88 | 425 | 1212 | 1064 | 858 | 573 | 152 | 452 | 439 |
| Window thread, median work in a frame, ms | 263.50 | 264.34 | 1.60 | 1.52 | 1.71 | 1.48 | 2.14 | 12.41 | 1.62 | 1.58 |
| Frames over 16.7 ms | 44 | 88 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `interface` | 59.4 / 44 | 87.8 / 88 | 391.9 / 425 | 1020.7 / 1212 | 1126.5 / 1064 | 727.5 / 858 | 639.1 / 573 | 169.2 / 152 | 420.1 / 452 | 354.2 / 439 |
| `view3d.scene` | 16.5 / 44 | 0.8 / 88 | 50.3 / 425 | 2.3 / 1212 | 50.6 / 1064 | 2.0 / 858 | 58.2 / 573 | 1.5 / 152 | 52.6 / 452 | 1.9 / 439 |
| `view3d.cloth_build` | 16.1 / 44 | 0.2 / 67 | 49.5 / 150 | 0.5 / 150 | 49.8 / 149 | 0.4 / 150 | 57.4 / 150 | 0.4 / 97 | 52.0 / 150 | 0.4 / 150 |
| `view3d.prepare` | 51.6 / 45 | 1.3 / 88 | 149.9 / 426 | 17.9 / 1213 | 150.0 / 1065 | 12.2 / 859 | 174.7 / 574 | 3.0 / 153 | 175.8 / 453 | 6.3 / 440 |
| `upload` (before only) | 51.0 / 44 | — | 143.5 / 150 | — | 134.9 / 150 | — | 164.2 / 150 | — | 168.8 / 150 | — |
| `upload.overlay` (after only) | — | 0.1 / 67 | — | 0.1 / 150 | — | 0.1 / 150 | — | 0.1 / 97 | — | 0.1 / 150 |
| `render.scene` | — | 35.1 / 67 | — | 54.9 / 150 | — | 48.1 / 150 | — | 34.1 / 97 | — | 46.2 / 150 |
| `render.solids` | — | 0.1 / 2 | — | 0.1 / 1 | — | 0.0 / 1 | — | 0.1 / 2 | — | 0.1 / 1 |
| `render.cloth` | — | 35.0 / 67 | — | 54.7 / 150 | — | 48.0 / 150 | — | 33.9 / 97 | — | 46.1 / 150 |
| `cloth.indices` | — | 0.5 / 67 | — | 0.0 / 150 | — | 0.0 / 150 | — | 0.3 / 97 | — | 0.0 / 150 |
| `cloth.vertices` | — | 16.2 / 67 | — | 35.4 / 150 | — | 32.9 / 150 | — | 24.7 / 97 | — | 22.0 / 150 |
| `cloth.write` | — | 18.2 / 67 | — | 19.1 / 150 | — | 14.9 / 150 | — | 8.8 / 97 | — | 23.9 / 150 |
| the wait for the next screen image | 11501.7 / 45 | 22845.4 / 88 | 16.7 / 426 | 48.5 / 1213 | 40.5 / 1065 | 33.2 / 859 | 27.5 / 574 | 7.4 / 153 | 19.7 / 453 | 18.8 / 440 |
| `solver.step` | 11484.9 / 150 | 23189.6 / 150 | 7061.5 / 150 | 20193.5 / 150 | 17723.9 / 150 | 14276.8 / 150 | 9521.6 / 150 | 20647.7 / 150 | 7505.3 / 150 | 7297.3 / 150 |

- The window thread's cost of a new snapshot. Small scene: before 0.21 and 0.16 ms, after 0.015 and 0.015 ms. Large scene: before 1.52, 1.29, 1.23, 1.48 and 1.47 ms, after 0.02, 0.12, 0.08, 0.04 and 0.05 ms. Before is `(sum(view3d.cloth_build) + sum(upload)) / calls(upload)`; after is `(sum(view3d.cloth_build) + sum(view3d.prepare)) / calls(render.scene)`, which also counts the camera written in every frame.
- No window frame of the large scene passed 16.7 ms from the 3D view's work. The frames over 16.7 ms are those of the first pair of each scene, all of them in the wait for the next screen image, about 0.26 s a frame in both builds (inferred: the display was off). In the fourth large pair's after run the window was minimised: 10.3 ms of its 12.4 ms a frame is the toolkit's sleep for a minimised window.
- The render thread prepares a snapshot of the large scene in 0.31 to 0.52 ms.
- The sums of `solver.step` differ up to threefold between runs of one build, so the pairs do not rank the builds. In the fifth pair, with equal load, they read 7,505 ms before and 7,297 ms after. In the slow runs the one-thread loops `linear.multiply` and `linear.precondition`, which are the same code in both builds, are slower by the same factor as the step, and the counts of conjugate gradient iterations are equal (10,301). Inferred: the processor gave the solver less speed in those runs (other programs, or a window that was not in front); the cause was not separated.
- When a scene is ready, against the frame that hands it over. Every cloth scene of a profile was matched with the `render.scene` span that prepared it. In the third and fifth after runs of the large scene 70 of 314 and 14 of 356 scenes were ready only after the `view3d.prepare` of the frame that handed them over had ended; in the second after run of the small scene 1 of 210. Three such frames of the third large run, in ms after the end of `view3d.cloth_build`: `view3d.prepare` ended at 0.35, 0.40 and 0.38, `render.scene` at 1.09, 1.54 and 0.70. So a frame can draw a set older than its scene, which is what the control layer's waits are for.
