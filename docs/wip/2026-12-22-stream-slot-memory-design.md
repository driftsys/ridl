# Memory of the stream slots of a server

Issue: driftsys/ridl#1554.

## Today

The generated `Streams` holds one `Option<Slot>` for each stream member and each
upload, and a slot holds its buffer inline: the limit of the member for bytes
and text (16,128 bytes by default), one element for a named element. A server
object therefore holds every buffer, running or not, and each nested instance
adds its own: 49 KB for one `Widget` of the test fixture, 780 KB for 16. `serve`
builds the object on the stack. The driver of an upload also moves the whole
slot out and back on every poll.

## Design

Each slot becomes `Option<Box<Slot>>`, named `::std::boxed::Box`. Starting a
stream allocates the slot; ending it, or dropping the server, frees it. An idle
slot is one pointer. The rule is one for every form: bytes, text, named
elements, uploads, uploads with a reply, and the reply of a duplex call.

- Every generated crate already links `alloc`: with no standard library, its
  root declares `extern crate alloc as std;`. So the path resolves in each
  configuration and no feature is needed.
- `ridl-rt` does not change, and still allocates nothing.
- Running out of memory at the start of a stream aborts, as it does for the
  `String` and `Vec` that a request decodes to.
- The behaviour of a stream does not change: the same `Busy`, budget, order of
  polling, and drop of the source.
- One consequence for single-file mode: a crate that is always `no_std` and
  includes one generated file needs the alias `extern crate alloc as std;` when
  the file has a stream or an upload, as it already does for strings, bytes,
  lists and maps.

## Alternatives considered

- **Box only the byte buffer.** It saves as much for bytes and text, but keeps
  the buffer of a named element, which can be as large as the limit, and the
  copy of the upload driver.
- **Share a fixed pool.** It allocates nothing while running, but a stream can
  be refused as `Busy` because of another instance. It fits a target that
  forbids allocation after start, and the generated code already allocates for
  strings and lists there.
- **A cargo feature that selects the layout.** Two layouts to test, for a
  configuration that no target needs: there is always an allocator.

## Done when

An idle stream slot holds no buffer, a test bounds the size of the server object
and its growth for each instance, the nested stream tests run on a thread with a
default stack, and the records state the new cost.
