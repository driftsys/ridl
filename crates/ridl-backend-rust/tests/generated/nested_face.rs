/// A level.
///
/// # Rules
///
/// - range 0 ..= 100
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(transparent)]
pub struct Level(::core::primitive::i64);
impl Level {
    /// Constructs the value, or returns an error when the value breaks a
    /// constraint that the generated code checks.
    pub fn new(
        value: ::core::primitive::i64,
    ) -> ::core::result::Result<Self, ::ridl_rt::payload::Violation> {
        Self::check(&value)?;
        ::core::result::Result::Ok(Self::new_unchecked(value))
    }
    pub(crate) fn check(
        value: &::core::primitive::i64,
    ) -> ::core::result::Result<(), ::ridl_rt::payload::Violation> {
        let value = *value;
        if value < 0 {
            return ::core::result::Result::Err(::ridl_rt::payload::Violation {
                type_name: ::core::option::Option::Some("Level"),
                rule: ::ridl_rt::payload::Rule::Range,
            });
        }
        if value > 100 {
            return ::core::result::Result::Err(::ridl_rt::payload::Violation {
                type_name: ::core::option::Option::Some("Level"),
                rule: ::ridl_rt::payload::Rule::Range,
            });
        }
        ::core::result::Result::Ok(())
    }
    /// Constructs the value without checking its constraints.
    ///
    /// Safe: nothing here relies on the invariant for memory
    /// soundness. Use it only for a value already known to satisfy
    /// the contract.
    pub const fn new_unchecked(value: ::core::primitive::i64) -> Self {
        Self(value)
    }
    pub const fn get(self) -> ::core::primitive::i64 {
        self.0
    }
}
impl ::core::convert::TryFrom<::core::primitive::i64> for Level {
    type Error = ::ridl_rt::payload::Violation;
    fn try_from(
        value: ::core::primitive::i64,
    ) -> ::core::result::Result<Self, Self::Error> {
        Self::new(value)
    }
}
impl ::core::convert::From<Level> for ::core::primitive::i64 {
    fn from(value: Level) -> Self {
        value.0
    }
}
#[allow(clippy::derivable_impls)]
impl ::core::default::Default for Level {
    fn default() -> Self {
        Level::new_unchecked(0)
    }
}
/// Three levels, larger than any `Screen` payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pair {
    /// The first level.
    ///
    /// # Rules
    ///
    /// - range 0 ..= 100
    pub a: Level,
    /// The second level.
    ///
    /// # Rules
    ///
    /// - range 0 ..= 100
    pub b: Level,
    /// The third level.
    ///
    /// # Rules
    ///
    /// - range 0 ..= 100
    pub c: Level,
}
#[allow(clippy::derivable_impls)]
impl ::core::default::Default for Pair {
    fn default() -> Self {
        Pair {
            a: <Level as ::core::default::Default>::default(),
            b: <Level as ::core::default::Default>::default(),
            c: <Level as ::core::default::Default>::default(),
        }
    }
}
/// A `Level` value in FlatBuffers bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(deprecated)]
pub struct LevelFbView<'a> {
    pub(crate) buf: &'a [::core::primitive::u8],
    pub(crate) table: ::core::primitive::usize,
}
#[allow(deprecated)]
impl<'a> ::ridl_rt::payload::View<'a> for LevelFbView<'a> {
    fn bytes(&self) -> &'a [::core::primitive::u8] {
        self.buf
    }
}
#[allow(deprecated)]
impl<'a> LevelFbView<'a> {
    /// The value the bytes hold. `Level` is one value, so this decodes it rather than borrowing it, which costs one read.
    pub fn value(&self) -> Level {
        __ridl_fb_decode_Level(self.buf, self.table)
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_encode_Level(
    value: &Level,
    builder: &mut ::ridl_rt::flatbuffers::Builder<'_>,
) -> ::core::result::Result<
    ::ridl_rt::flatbuffers::Pos,
    ::ridl_rt::payload::EncodeError,
> {
    ::core::result::Result::Ok({
        let __box = [
            ::ridl_rt::flatbuffers::TableField {
                slot: 0u16,
                offset: 4u16,
                value: {
                    let __s = *value;
                    ::ridl_rt::flatbuffers::Field::U8(__s.get() as ::core::primitive::u8)
                },
            },
        ];
        builder.push_table(5usize, 4usize, 1u16, &__box)?
    })
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_verify_Level(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    if let ::core::option::Option::Some(__p) = ::ridl_rt::flatbuffers::field(
            buf,
            table,
            0u16,
            1usize,
        )
        .map_err(::ridl_rt::payload::VerifyError::Structure)?
    {
        let __raw = ::ridl_rt::flatbuffers::read_u8(buf, __p)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        Level::check(&(::core::primitive::i64::from(__raw)))
            .map_err(::ridl_rt::payload::VerifyError::Contract)?;
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_decode_Level(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> Level {
    match ::ridl_rt::flatbuffers::field(buf, table, 0u16, 1usize) {
        ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
            Level::new_unchecked(
                ::core::primitive::i64::from(
                    ::ridl_rt::flatbuffers::read_u8(buf, __p).unwrap_or(0u8),
                ),
            )
        }
        _ => Level::new_unchecked(0i64),
    }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for Level {
    /// The largest FlatBuffers buffer any legal `Level` encodes to: 43 bytes.
    const MAX_SIZE: ::core::primitive::usize = 43usize;
    type Buffer = [::core::primitive::u8; 43usize];
    const BUFFER: Self::Buffer = [0u8; 43usize];
    type View<'a> = LevelFbView<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, LevelFbView<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let mut builder = ::ridl_rt::flatbuffers::Builder::new(out);
        let __root = __ridl_fb_encode_Level(self, &mut builder)?;
        let bytes = builder.finish(__root, 8usize)?;
        let table = ::ridl_rt::flatbuffers::root(bytes).unwrap_or(0usize);
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: LevelFbView { buf: bytes, table },
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<LevelFbView<'_>, ::ridl_rt::payload::VerifyError> {
        let table = ::ridl_rt::flatbuffers::root(buf)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        __ridl_fb_verify_Level(buf, table)?;
        ::core::result::Result::Ok(LevelFbView { buf, table })
    }
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::FlatBuffers>,
    ) -> Self {
        let __view = r.view();
        __ridl_fb_decode_Level(__view.buf, __view.table)
    }
}
/// A `Pair` value in FlatBuffers bytes, read in place without copying it.
///
/// A scalar, a string, a byte sequence and a nested table are
/// read in place and allocate nothing. A union and a collection
/// are decoded on access instead: a union's arms and a
/// collection's elements have no one view type to hand back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(deprecated)]
pub struct PairFbView<'a> {
    pub(crate) buf: &'a [::core::primitive::u8],
    pub(crate) table: ::core::primitive::usize,
}
#[allow(deprecated)]
impl<'a> ::ridl_rt::payload::View<'a> for PairFbView<'a> {
    fn bytes(&self) -> &'a [::core::primitive::u8] {
        self.buf
    }
}
#[allow(deprecated)]
impl<'a> PairFbView<'a> {
    /// Reads `Pair`'s `a` field in place.
    pub fn a(&self) -> Level {
        match ::ridl_rt::flatbuffers::field(self.buf, self.table, 0u16, 1usize) {
            ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
                Level::new_unchecked(
                    ::core::primitive::i64::from(
                        ::ridl_rt::flatbuffers::read_u8(self.buf, __p).unwrap_or(0u8),
                    ),
                )
            }
            _ => Level::new_unchecked(0i64),
        }
    }
    /// Reads `Pair`'s `b` field in place.
    pub fn b(&self) -> Level {
        match ::ridl_rt::flatbuffers::field(self.buf, self.table, 1u16, 1usize) {
            ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
                Level::new_unchecked(
                    ::core::primitive::i64::from(
                        ::ridl_rt::flatbuffers::read_u8(self.buf, __p).unwrap_or(0u8),
                    ),
                )
            }
            _ => Level::new_unchecked(0i64),
        }
    }
    /// Reads `Pair`'s `c` field in place.
    pub fn c(&self) -> Level {
        match ::ridl_rt::flatbuffers::field(self.buf, self.table, 2u16, 1usize) {
            ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
                Level::new_unchecked(
                    ::core::primitive::i64::from(
                        ::ridl_rt::flatbuffers::read_u8(self.buf, __p).unwrap_or(0u8),
                    ),
                )
            }
            _ => Level::new_unchecked(0i64),
        }
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_encode_Pair(
    value: &Pair,
    builder: &mut ::ridl_rt::flatbuffers::Builder<'_>,
) -> ::core::result::Result<
    ::ridl_rt::flatbuffers::Pos,
    ::ridl_rt::payload::EncodeError,
> {
    let mut __fields = [::ridl_rt::flatbuffers::TableField {
        slot: 0u16,
        offset: 4u16,
        value: ::ridl_rt::flatbuffers::Field::Bool(false),
    }; 3usize];
    let mut __n = 0usize;
    __fields[__n] = ::ridl_rt::flatbuffers::TableField {
        slot: 0u16,
        offset: 4u16,
        value: {
            let __s = value.a;
            ::ridl_rt::flatbuffers::Field::U8(__s.get() as ::core::primitive::u8)
        },
    };
    __n += 1;
    __fields[__n] = ::ridl_rt::flatbuffers::TableField {
        slot: 1u16,
        offset: 5u16,
        value: {
            let __s = value.b;
            ::ridl_rt::flatbuffers::Field::U8(__s.get() as ::core::primitive::u8)
        },
    };
    __n += 1;
    __fields[__n] = ::ridl_rt::flatbuffers::TableField {
        slot: 2u16,
        offset: 6u16,
        value: {
            let __s = value.c;
            ::ridl_rt::flatbuffers::Field::U8(__s.get() as ::core::primitive::u8)
        },
    };
    __n += 1;
    builder.push_table(7usize, 4usize, 3u16, &__fields[..__n])
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_verify_Pair(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    if let ::core::option::Option::Some(__p) = ::ridl_rt::flatbuffers::field(
            buf,
            table,
            0u16,
            1usize,
        )
        .map_err(::ridl_rt::payload::VerifyError::Structure)?
    {
        let __raw = ::ridl_rt::flatbuffers::read_u8(buf, __p)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        Level::check(&(::core::primitive::i64::from(__raw)))
            .map_err(::ridl_rt::payload::VerifyError::Contract)?;
    }
    if let ::core::option::Option::Some(__p) = ::ridl_rt::flatbuffers::field(
            buf,
            table,
            1u16,
            1usize,
        )
        .map_err(::ridl_rt::payload::VerifyError::Structure)?
    {
        let __raw = ::ridl_rt::flatbuffers::read_u8(buf, __p)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        Level::check(&(::core::primitive::i64::from(__raw)))
            .map_err(::ridl_rt::payload::VerifyError::Contract)?;
    }
    if let ::core::option::Option::Some(__p) = ::ridl_rt::flatbuffers::field(
            buf,
            table,
            2u16,
            1usize,
        )
        .map_err(::ridl_rt::payload::VerifyError::Structure)?
    {
        let __raw = ::ridl_rt::flatbuffers::read_u8(buf, __p)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        Level::check(&(::core::primitive::i64::from(__raw)))
            .map_err(::ridl_rt::payload::VerifyError::Contract)?;
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_decode_Pair(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> Pair {
    Pair {
        a: match ::ridl_rt::flatbuffers::field(buf, table, 0u16, 1usize) {
            ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
                Level::new_unchecked(
                    ::core::primitive::i64::from(
                        ::ridl_rt::flatbuffers::read_u8(buf, __p).unwrap_or(0u8),
                    ),
                )
            }
            _ => Level::new_unchecked(0i64),
        },
        b: match ::ridl_rt::flatbuffers::field(buf, table, 1u16, 1usize) {
            ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
                Level::new_unchecked(
                    ::core::primitive::i64::from(
                        ::ridl_rt::flatbuffers::read_u8(buf, __p).unwrap_or(0u8),
                    ),
                )
            }
            _ => Level::new_unchecked(0i64),
        },
        c: match ::ridl_rt::flatbuffers::field(buf, table, 2u16, 1usize) {
            ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
                Level::new_unchecked(
                    ::core::primitive::i64::from(
                        ::ridl_rt::flatbuffers::read_u8(buf, __p).unwrap_or(0u8),
                    ),
                )
            }
            _ => Level::new_unchecked(0i64),
        },
    }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for Pair {
    /// The largest FlatBuffers buffer any legal `Pair` encodes to: 63 bytes.
    const MAX_SIZE: ::core::primitive::usize = 63usize;
    type Buffer = [::core::primitive::u8; 63usize];
    const BUFFER: Self::Buffer = [0u8; 63usize];
    type View<'a> = PairFbView<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, PairFbView<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let mut builder = ::ridl_rt::flatbuffers::Builder::new(out);
        let __root = __ridl_fb_encode_Pair(self, &mut builder)?;
        let bytes = builder.finish(__root, 8usize)?;
        let table = ::ridl_rt::flatbuffers::root(bytes).unwrap_or(0usize);
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: PairFbView { buf: bytes, table },
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<PairFbView<'_>, ::ridl_rt::payload::VerifyError> {
        let table = ::ridl_rt::flatbuffers::root(buf)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        __ridl_fb_verify_Pair(buf, table)?;
        ::core::result::Result::Ok(PairFbView { buf, table })
    }
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::FlatBuffers>,
    ) -> Self {
        let __view = r.view();
        __ridl_fb_decode_Pair(__view.buf, __view.table)
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_len_Level(value: &Level) -> ::core::primitive::usize {
    let mut __n = 0usize;
    {
        let __s = *value;
        let __r = __s.get() as ::core::primitive::u64;
        if __r != 0 {
            __n = __n.saturating_add(1usize + ::ridl_rt::proto3::varint_len(__r));
        }
    }
    __n
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_encode_Level(
    value: &Level,
    writer: &mut ::ridl_rt::proto3::Writer<'_>,
) -> ::core::result::Result<(), ::ridl_rt::payload::EncodeError> {
    {
        let __s = *value;
        let __r = __s.get() as ::core::primitive::u64;
        if __r != 0 {
            writer.tag(1u32, ::ridl_rt::proto3::WireType::Varint);
            writer.varint(__r);
        }
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_verify_Level(
    buf: &[::core::primitive::u8],
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    let mut __seen = [false; 1usize];
    let mut __reader = ::ridl_rt::proto3::Reader::new(buf);
    while let ::core::option::Option::Some(__field) = __reader.next() {
        let __field = __field.map_err(::ridl_rt::payload::VerifyError::Structure)?;
        if __field.number == 1u32 {
            if __seen[0usize] {
                return ::core::result::Result::Err(
                    ::ridl_rt::payload::VerifyError::Structure(
                        ::ridl_rt::payload::Malformed::Duplicate,
                    ),
                );
            }
            __seen[0usize] = true;
            match __field.value {
                ::ridl_rt::proto3::Value::Varint(__raw) => {
                    let __v = ::core::primitive::i64::from(
                        ::ridl_rt::proto3::narrow_u32(__raw)
                            .map_err(::ridl_rt::payload::VerifyError::Structure)?,
                    );
                    Level::check(&__v)
                        .map_err(::ridl_rt::payload::VerifyError::Contract)?;
                }
                _ => {
                    return ::core::result::Result::Err(
                        ::ridl_rt::payload::VerifyError::Structure(
                            ::ridl_rt::payload::Malformed::WireType,
                        ),
                    );
                }
            }
        }
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_decode_Level(buf: &[::core::primitive::u8]) -> Level {
    let mut __f0 = Level::new_unchecked(0i64);
    let mut __reader = ::ridl_rt::proto3::Reader::new(buf);
    while let ::core::option::Option::Some(::core::result::Result::Ok(__field)) = __reader
        .next()
    {
        if __field.number == 1u32 {
            if let ::ridl_rt::proto3::Value::Varint(__raw) = __field.value {
                __f0 = Level::new_unchecked(
                    ::core::primitive::i64::from(
                        ::ridl_rt::proto3::narrow_u32(__raw).unwrap_or(0u32),
                    ),
                );
            }
        }
    }
    __f0
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for Level {
    /// The largest proto3 message any legal `Level` encodes to: 6 bytes.
    const MAX_SIZE: ::core::primitive::usize = 6usize;
    type Buffer = [::core::primitive::u8; 6usize];
    const BUFFER: Self::Buffer = [0u8; 6usize];
    type View<'a> = ::ridl_rt::proto3::Verified<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, ::ridl_rt::proto3::Verified<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let __needed = __ridl_pb_len_Level(self);
        ::ridl_rt::proto3::check_capacity(__needed, out)?;
        let mut __writer = ::ridl_rt::proto3::Writer::new(out);
        __ridl_pb_encode_Level(self, &mut __writer)?;
        let bytes = __writer.finish()?;
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: ::ridl_rt::proto3::Verified::new(bytes),
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::proto3::Verified<'_>,
        ::ridl_rt::payload::VerifyError,
    > {
        __ridl_pb_verify_Level(buf)?;
        ::core::result::Result::Ok(::ridl_rt::proto3::Verified::new(buf))
    }
    #[allow(clippy::collapsible_if)]
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::Proto3>,
    ) -> Self {
        __ridl_pb_decode_Level(::ridl_rt::payload::View::bytes(r.view()))
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_len_Pair(value: &Pair) -> ::core::primitive::usize {
    let mut __n = 0usize;
    {
        let __s = value.a;
        let __r = __s.get() as ::core::primitive::u64;
        if __r != 0 {
            __n = __n.saturating_add(1usize + ::ridl_rt::proto3::varint_len(__r));
        }
    }
    {
        let __s = value.b;
        let __r = __s.get() as ::core::primitive::u64;
        if __r != 0 {
            __n = __n.saturating_add(1usize + ::ridl_rt::proto3::varint_len(__r));
        }
    }
    {
        let __s = value.c;
        let __r = __s.get() as ::core::primitive::u64;
        if __r != 0 {
            __n = __n.saturating_add(1usize + ::ridl_rt::proto3::varint_len(__r));
        }
    }
    __n
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_encode_Pair(
    value: &Pair,
    writer: &mut ::ridl_rt::proto3::Writer<'_>,
) -> ::core::result::Result<(), ::ridl_rt::payload::EncodeError> {
    {
        let __s = value.a;
        let __r = __s.get() as ::core::primitive::u64;
        if __r != 0 {
            writer.tag(1u32, ::ridl_rt::proto3::WireType::Varint);
            writer.varint(__r);
        }
    }
    {
        let __s = value.b;
        let __r = __s.get() as ::core::primitive::u64;
        if __r != 0 {
            writer.tag(2u32, ::ridl_rt::proto3::WireType::Varint);
            writer.varint(__r);
        }
    }
    {
        let __s = value.c;
        let __r = __s.get() as ::core::primitive::u64;
        if __r != 0 {
            writer.tag(3u32, ::ridl_rt::proto3::WireType::Varint);
            writer.varint(__r);
        }
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_verify_Pair(
    buf: &[::core::primitive::u8],
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    let mut __seen = [false; 3usize];
    let mut __reader = ::ridl_rt::proto3::Reader::new(buf);
    while let ::core::option::Option::Some(__field) = __reader.next() {
        let __field = __field.map_err(::ridl_rt::payload::VerifyError::Structure)?;
        match __field.number {
            1u32 => {
                if __seen[0usize] {
                    return ::core::result::Result::Err(
                        ::ridl_rt::payload::VerifyError::Structure(
                            ::ridl_rt::payload::Malformed::Duplicate,
                        ),
                    );
                }
                __seen[0usize] = true;
                match __field.value {
                    ::ridl_rt::proto3::Value::Varint(__raw) => {
                        let __v = ::core::primitive::i64::from(
                            ::ridl_rt::proto3::narrow_u32(__raw)
                                .map_err(::ridl_rt::payload::VerifyError::Structure)?,
                        );
                        Level::check(&__v)
                            .map_err(::ridl_rt::payload::VerifyError::Contract)?;
                    }
                    _ => {
                        return ::core::result::Result::Err(
                            ::ridl_rt::payload::VerifyError::Structure(
                                ::ridl_rt::payload::Malformed::WireType,
                            ),
                        );
                    }
                }
            }
            2u32 => {
                if __seen[1usize] {
                    return ::core::result::Result::Err(
                        ::ridl_rt::payload::VerifyError::Structure(
                            ::ridl_rt::payload::Malformed::Duplicate,
                        ),
                    );
                }
                __seen[1usize] = true;
                match __field.value {
                    ::ridl_rt::proto3::Value::Varint(__raw) => {
                        let __v = ::core::primitive::i64::from(
                            ::ridl_rt::proto3::narrow_u32(__raw)
                                .map_err(::ridl_rt::payload::VerifyError::Structure)?,
                        );
                        Level::check(&__v)
                            .map_err(::ridl_rt::payload::VerifyError::Contract)?;
                    }
                    _ => {
                        return ::core::result::Result::Err(
                            ::ridl_rt::payload::VerifyError::Structure(
                                ::ridl_rt::payload::Malformed::WireType,
                            ),
                        );
                    }
                }
            }
            3u32 => {
                if __seen[2usize] {
                    return ::core::result::Result::Err(
                        ::ridl_rt::payload::VerifyError::Structure(
                            ::ridl_rt::payload::Malformed::Duplicate,
                        ),
                    );
                }
                __seen[2usize] = true;
                match __field.value {
                    ::ridl_rt::proto3::Value::Varint(__raw) => {
                        let __v = ::core::primitive::i64::from(
                            ::ridl_rt::proto3::narrow_u32(__raw)
                                .map_err(::ridl_rt::payload::VerifyError::Structure)?,
                        );
                        Level::check(&__v)
                            .map_err(::ridl_rt::payload::VerifyError::Contract)?;
                    }
                    _ => {
                        return ::core::result::Result::Err(
                            ::ridl_rt::payload::VerifyError::Structure(
                                ::ridl_rt::payload::Malformed::WireType,
                            ),
                        );
                    }
                }
            }
            _ => {}
        }
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_decode_Pair(buf: &[::core::primitive::u8]) -> Pair {
    let mut __f0 = Level::new_unchecked(0i64);
    let mut __f1 = Level::new_unchecked(0i64);
    let mut __f2 = Level::new_unchecked(0i64);
    let mut __reader = ::ridl_rt::proto3::Reader::new(buf);
    while let ::core::option::Option::Some(::core::result::Result::Ok(__field)) = __reader
        .next()
    {
        match __field.number {
            1u32 => {
                if let ::ridl_rt::proto3::Value::Varint(__raw) = __field.value {
                    __f0 = Level::new_unchecked(
                        ::core::primitive::i64::from(
                            ::ridl_rt::proto3::narrow_u32(__raw).unwrap_or(0u32),
                        ),
                    );
                }
            }
            2u32 => {
                if let ::ridl_rt::proto3::Value::Varint(__raw) = __field.value {
                    __f1 = Level::new_unchecked(
                        ::core::primitive::i64::from(
                            ::ridl_rt::proto3::narrow_u32(__raw).unwrap_or(0u32),
                        ),
                    );
                }
            }
            3u32 => {
                if let ::ridl_rt::proto3::Value::Varint(__raw) = __field.value {
                    __f2 = Level::new_unchecked(
                        ::core::primitive::i64::from(
                            ::ridl_rt::proto3::narrow_u32(__raw).unwrap_or(0u32),
                        ),
                    );
                }
            }
            _ => {}
        }
    }
    Pair { a: __f0, b: __f1, c: __f2 }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for Pair {
    /// The largest proto3 message any legal `Pair` encodes to: 18 bytes.
    const MAX_SIZE: ::core::primitive::usize = 18usize;
    type Buffer = [::core::primitive::u8; 18usize];
    const BUFFER: Self::Buffer = [0u8; 18usize];
    type View<'a> = ::ridl_rt::proto3::Verified<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, ::ridl_rt::proto3::Verified<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let __needed = __ridl_pb_len_Pair(self);
        ::ridl_rt::proto3::check_capacity(__needed, out)?;
        let mut __writer = ::ridl_rt::proto3::Writer::new(out);
        __ridl_pb_encode_Pair(self, &mut __writer)?;
        let bytes = __writer.finish()?;
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: ::ridl_rt::proto3::Verified::new(bytes),
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::proto3::Verified<'_>,
        ::ridl_rt::payload::VerifyError,
    > {
        __ridl_pb_verify_Pair(buf)?;
        ::core::result::Result::Ok(::ridl_rt::proto3::Verified::new(buf))
    }
    #[allow(clippy::collapsible_if)]
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::Proto3>,
    ) -> Self {
        __ridl_pb_decode_Pair(::ridl_rt::payload::View::bytes(r.view()))
    }
}
/// Descriptor for interface `Widget`: its catalog, number, name and members, as `ridl_rt::contract::Interface`.
///
/// Its size table in FlatBuffers is `<Widget as Sizes<FlatBuffers>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
///
/// Its size table in proto3 is `<Widget as Sizes<Proto3>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
pub struct Widget;
impl ::ridl_rt::contract::Interface for Widget {
    const CATALOG: &'static ::ridl_rt::contract::CatalogRef = &::ridl_rt::contract::CatalogRef {
        name: "face.nested",
        hash: ::ridl_rt::contract::CatalogHash([
            125, 84, 185, 229, 190, 179, 105, 37, 252, 122, 51, 185, 130, 131, 9, 21, 1,
            55, 172, 128, 149, 193, 8, 99, 215, 193, 107, 69, 231, 44, 175, 249,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            165, 145, 12, 33, 188, 226, 21, 27, 198, 48, 247, 242, 82, 38, 11, 197, 132,
            4, 9, 110, 26, 35, 19, 188, 224, 211, 60, 137, 212, 230, 94, 21,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(
        10,
    );
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Widget";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(1),
            kind: ::ridl_rt::contract::Kind::Signal,
            name: "level",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::StrictPeriodic,
                min: ::core::option::Option::Some(::ridl_rt::sample::Duration(10000)),
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(10000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Level",
                },
            ],
            streams: &[],
        },
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(2),
            kind: ::ridl_rt::contract::Kind::Event,
            name: "moved",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::Some(::ridl_rt::sample::Duration(100000)),
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(1000000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Pair",
                },
            ],
            streams: &[],
        },
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(3),
            kind: ::ridl_rt::contract::Kind::Command,
            name: "setLevel",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(50000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Level",
                },
            ],
            streams: &[],
        },
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(4),
            kind: ::ridl_rt::contract::Kind::Query,
            name: "read",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(200000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Level",
                },
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Pair",
                },
            ],
            streams: &[],
        },
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Widget {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
        <Pair as ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers>>::MAX_SIZE
            as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64
            + <Pair as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Pair as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
        ];
        let mut max = 0usize;
        let mut index = 0usize;
        while index < sizes.len() {
            if sizes[index] > max {
                max = sizes[index];
            }
            index += 1;
        }
        max
    };
    const EVENT_SOURCE_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Pair as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
        ];
        let mut max = 0usize;
        let mut index = 0usize;
        while index < sizes.len() {
            if sizes[index] > max {
                max = sizes[index];
            }
            index += 1;
        }
        max
    };
    type ClaimBuffer = [::core::primitive::u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::FlatBuffers,
    >>::MAX_BUFFER_SIZE];
    type EventBuffer = [::core::primitive::u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::FlatBuffers,
    >>::EVENT_SOURCE_BUFFER_SIZE];
    const CLAIM_BUFFER: Self::ClaimBuffer = [0u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::FlatBuffers,
    >>::MAX_BUFFER_SIZE];
    const EVENT_BUFFER: Self::EventBuffer = [0u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::FlatBuffers,
    >>::EVENT_SOURCE_BUFFER_SIZE];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::Proto3> for Widget {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
        <Pair as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64
            + <Pair as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Pair as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE,
        ];
        let mut max = 0usize;
        let mut index = 0usize;
        while index < sizes.len() {
            if sizes[index] > max {
                max = sizes[index];
            }
            index += 1;
        }
        max
    };
    const EVENT_SOURCE_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Pair as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE,
        ];
        let mut max = 0usize;
        let mut index = 0usize;
        while index < sizes.len() {
            if sizes[index] > max {
                max = sizes[index];
            }
            index += 1;
        }
        max
    };
    type ClaimBuffer = [::core::primitive::u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::Proto3,
    >>::MAX_BUFFER_SIZE];
    type EventBuffer = [::core::primitive::u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::Proto3,
    >>::EVENT_SOURCE_BUFFER_SIZE];
    const CLAIM_BUFFER: Self::ClaimBuffer = [0u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::Proto3,
    >>::MAX_BUFFER_SIZE];
    const EVENT_BUFFER: Self::EventBuffer = [0u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::Proto3,
    >>::EVENT_SOURCE_BUFFER_SIZE];
}
#[doc(hidden)]
pub struct WidgetLevel;
impl ::ridl_rt::contract::Interaction for WidgetLevel {
    type Iface = Widget;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Widget as ::ridl_rt::contract::Interface>::MEMBERS[0];
    const ROW: ::core::primitive::usize = 0;
}
impl ::ridl_rt::contract::Signal for WidgetLevel {
    type Payload = Level;
    fn init() -> Self::Payload {
        <Level as ::core::default::Default>::default()
    }
}
#[doc(hidden)]
pub struct WidgetMoved;
impl ::ridl_rt::contract::Interaction for WidgetMoved {
    type Iface = Widget;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Widget as ::ridl_rt::contract::Interface>::MEMBERS[1];
    const ROW: ::core::primitive::usize = 1;
}
impl ::ridl_rt::contract::Event for WidgetMoved {
    type Payload = Pair;
}
#[doc(hidden)]
pub struct WidgetSetLevel;
impl ::ridl_rt::contract::Interaction for WidgetSetLevel {
    type Iface = Widget;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Widget as ::ridl_rt::contract::Interface>::MEMBERS[2];
    const ROW: ::core::primitive::usize = 2;
}
impl ::ridl_rt::contract::Command for WidgetSetLevel {
    type Args = Level;
    fn require(_args: &Self::Args) -> ::core::result::Result<(), ()> {
        ::core::result::Result::Ok(())
    }
}
#[doc(hidden)]
pub struct WidgetRead;
impl ::ridl_rt::contract::Interaction for WidgetRead {
    type Iface = Widget;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Widget as ::ridl_rt::contract::Interface>::MEMBERS[3];
    const ROW: ::core::primitive::usize = 3;
}
impl ::ridl_rt::contract::Query for WidgetRead {
    type Args = Level;
    type Reply = Pair;
    fn require(_args: &Self::Args) -> ::core::result::Result<(), ()> {
        ::core::result::Result::Ok(())
    }
    fn ensure(
        _args: &Self::Args,
        _reply: &Self::Reply,
    ) -> ::core::result::Result<(), ()> {
        ::core::result::Result::Ok(())
    }
}
/// Descriptor for interface `Screen`: its catalog, number, name and members, as `ridl_rt::contract::Interface`.
///
/// Its size table in FlatBuffers is `<Screen as Sizes<FlatBuffers>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
///
/// Its size table in proto3 is `<Screen as Sizes<Proto3>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
pub struct Screen;
impl ::ridl_rt::contract::Interface for Screen {
    const CATALOG: &'static ::ridl_rt::contract::CatalogRef = &::ridl_rt::contract::CatalogRef {
        name: "face.nested",
        hash: ::ridl_rt::contract::CatalogHash([
            125, 84, 185, 229, 190, 179, 105, 37, 252, 122, 51, 185, 130, 131, 9, 21, 1,
            55, 172, 128, 149, 193, 8, 99, 215, 193, 107, 69, 231, 44, 175, 249,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            129, 179, 62, 181, 239, 33, 5, 114, 230, 0, 177, 8, 50, 86, 45, 194, 102, 44,
            222, 12, 35, 132, 26, 250, 164, 240, 84, 50, 171, 110, 162, 54,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(3);
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Screen";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(1),
            kind: ::ridl_rt::contract::Kind::Signal,
            name: "brightness",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::StrictPeriodic,
                min: ::core::option::Option::Some(::ridl_rt::sample::Duration(10000)),
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(10000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Level",
                },
            ],
            streams: &[],
        },
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(2),
            kind: ::ridl_rt::contract::Kind::Event,
            name: "dimmed",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::Some(::ridl_rt::sample::Duration(100000)),
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(1000000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Level",
                },
            ],
            streams: &[],
        },
    ];
    const NESTED: &'static [::ridl_rt::contract::NestedInstance] = &[
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(4),
            "Screen.slot0",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(5),
            "Screen.slots.0",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(6),
            "Screen.slots.1",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(7),
            "Screen.slots.2",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(8),
            "Screen.slots.3",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(9),
            "Screen.slots.4",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Screen {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Widget as ::ridl_rt::contract::Sizes<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_BUFFER_SIZE,
        ];
        let mut max = 0usize;
        let mut index = 0usize;
        while index < sizes.len() {
            if sizes[index] > max {
                max = sizes[index];
            }
            index += 1;
        }
        max
    };
    const EVENT_SOURCE_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Widget as ::ridl_rt::contract::Sizes<
                ::ridl_rt::encoding::FlatBuffers,
            >>::EVENT_SOURCE_BUFFER_SIZE,
        ];
        let mut max = 0usize;
        let mut index = 0usize;
        while index < sizes.len() {
            if sizes[index] > max {
                max = sizes[index];
            }
            index += 1;
        }
        max
    };
    type ClaimBuffer = [::core::primitive::u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::FlatBuffers,
    >>::MAX_BUFFER_SIZE];
    type EventBuffer = [::core::primitive::u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::FlatBuffers,
    >>::EVENT_SOURCE_BUFFER_SIZE];
    const CLAIM_BUFFER: Self::ClaimBuffer = [0u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::FlatBuffers,
    >>::MAX_BUFFER_SIZE];
    const EVENT_BUFFER: Self::EventBuffer = [0u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::FlatBuffers,
    >>::EVENT_SOURCE_BUFFER_SIZE];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::Proto3> for Screen {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Widget as ::ridl_rt::contract::Sizes<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_BUFFER_SIZE,
        ];
        let mut max = 0usize;
        let mut index = 0usize;
        while index < sizes.len() {
            if sizes[index] > max {
                max = sizes[index];
            }
            index += 1;
        }
        max
    };
    const EVENT_SOURCE_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Widget as ::ridl_rt::contract::Sizes<
                ::ridl_rt::encoding::Proto3,
            >>::EVENT_SOURCE_BUFFER_SIZE,
        ];
        let mut max = 0usize;
        let mut index = 0usize;
        while index < sizes.len() {
            if sizes[index] > max {
                max = sizes[index];
            }
            index += 1;
        }
        max
    };
    type ClaimBuffer = [::core::primitive::u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::Proto3,
    >>::MAX_BUFFER_SIZE];
    type EventBuffer = [::core::primitive::u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::Proto3,
    >>::EVENT_SOURCE_BUFFER_SIZE];
    const CLAIM_BUFFER: Self::ClaimBuffer = [0u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::Proto3,
    >>::MAX_BUFFER_SIZE];
    const EVENT_BUFFER: Self::EventBuffer = [0u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::Proto3,
    >>::EVENT_SOURCE_BUFFER_SIZE];
}
#[doc(hidden)]
pub struct ScreenBrightness;
impl ::ridl_rt::contract::Interaction for ScreenBrightness {
    type Iface = Screen;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Screen as ::ridl_rt::contract::Interface>::MEMBERS[0];
    const ROW: ::core::primitive::usize = 0;
}
impl ::ridl_rt::contract::Signal for ScreenBrightness {
    type Payload = Level;
    fn init() -> Self::Payload {
        <Level as ::core::default::Default>::default()
    }
}
#[doc(hidden)]
pub struct ScreenDimmed;
impl ::ridl_rt::contract::Interaction for ScreenDimmed {
    type Iface = Screen;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Screen as ::ridl_rt::contract::Interface>::MEMBERS[1];
    const ROW: ::core::primitive::usize = 1;
}
impl ::ridl_rt::contract::Event for ScreenDimmed {
    type Payload = Level;
}
#[doc(hidden)]
pub struct ScreenSlots;
impl ::ridl_rt::contract::NestedMember for ScreenSlots {
    type Outer = Screen;
    type Iface = Widget;
    const INSTANCES: &'static [::ridl_rt::contract::InterfaceNo] = &[
        ::ridl_rt::contract::InterfaceNo(5),
        ::ridl_rt::contract::InterfaceNo(6),
        ::ridl_rt::contract::InterfaceNo(7),
        ::ridl_rt::contract::InterfaceNo(8),
        ::ridl_rt::contract::InterfaceNo(9),
    ];
}
#[doc(hidden)]
pub struct ScreenSlot0;
impl ::ridl_rt::contract::NestedMember for ScreenSlot0 {
    type Outer = Screen;
    type Iface = Widget;
    const INSTANCES: &'static [::ridl_rt::contract::InterfaceNo] = &[
        ::ridl_rt::contract::InterfaceNo(4),
    ];
}
/// Descriptor for interface `Panel`: its catalog, number, name and members, as `ridl_rt::contract::Interface`.
///
/// Its size table in FlatBuffers is `<Panel as Sizes<FlatBuffers>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
///
/// Its size table in proto3 is `<Panel as Sizes<Proto3>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
pub struct Panel;
impl ::ridl_rt::contract::Interface for Panel {
    const CATALOG: &'static ::ridl_rt::contract::CatalogRef = &::ridl_rt::contract::CatalogRef {
        name: "face.nested",
        hash: ::ridl_rt::contract::CatalogHash([
            125, 84, 185, 229, 190, 179, 105, 37, 252, 122, 51, 185, 130, 131, 9, 21, 1,
            55, 172, 128, 149, 193, 8, 99, 215, 193, 107, 69, 231, 44, 175, 249,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            153, 15, 206, 129, 16, 111, 58, 89, 79, 20, 148, 126, 118, 73, 96, 204, 118,
            147, 204, 233, 243, 198, 87, 41, 249, 81, 25, 149, 211, 165, 8, 23,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(1);
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Panel";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(1),
            kind: ::ridl_rt::contract::Kind::Command,
            name: "dim",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(50000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Level",
                },
            ],
            streams: &[],
        },
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(2),
            kind: ::ridl_rt::contract::Kind::Query,
            name: "glow",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(200000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Level",
                },
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Level",
                },
            ],
            streams: &[],
        },
    ];
    const NESTED: &'static [::ridl_rt::contract::NestedInstance] = &[
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(2),
            "Panel.widget",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Panel {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64
            + <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Widget as ::ridl_rt::contract::Sizes<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_BUFFER_SIZE,
        ];
        let mut max = 0usize;
        let mut index = 0usize;
        while index < sizes.len() {
            if sizes[index] > max {
                max = sizes[index];
            }
            index += 1;
        }
        max
    };
    const EVENT_SOURCE_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Widget as ::ridl_rt::contract::Sizes<
                ::ridl_rt::encoding::FlatBuffers,
            >>::EVENT_SOURCE_BUFFER_SIZE,
        ];
        let mut max = 0usize;
        let mut index = 0usize;
        while index < sizes.len() {
            if sizes[index] > max {
                max = sizes[index];
            }
            index += 1;
        }
        max
    };
    type ClaimBuffer = [::core::primitive::u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::FlatBuffers,
    >>::MAX_BUFFER_SIZE];
    type EventBuffer = [::core::primitive::u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::FlatBuffers,
    >>::EVENT_SOURCE_BUFFER_SIZE];
    const CLAIM_BUFFER: Self::ClaimBuffer = [0u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::FlatBuffers,
    >>::MAX_BUFFER_SIZE];
    const EVENT_BUFFER: Self::EventBuffer = [0u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::FlatBuffers,
    >>::EVENT_SOURCE_BUFFER_SIZE];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::Proto3> for Panel {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64
            + <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Widget as ::ridl_rt::contract::Sizes<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_BUFFER_SIZE,
        ];
        let mut max = 0usize;
        let mut index = 0usize;
        while index < sizes.len() {
            if sizes[index] > max {
                max = sizes[index];
            }
            index += 1;
        }
        max
    };
    const EVENT_SOURCE_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Widget as ::ridl_rt::contract::Sizes<
                ::ridl_rt::encoding::Proto3,
            >>::EVENT_SOURCE_BUFFER_SIZE,
        ];
        let mut max = 0usize;
        let mut index = 0usize;
        while index < sizes.len() {
            if sizes[index] > max {
                max = sizes[index];
            }
            index += 1;
        }
        max
    };
    type ClaimBuffer = [::core::primitive::u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::Proto3,
    >>::MAX_BUFFER_SIZE];
    type EventBuffer = [::core::primitive::u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::Proto3,
    >>::EVENT_SOURCE_BUFFER_SIZE];
    const CLAIM_BUFFER: Self::ClaimBuffer = [0u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::Proto3,
    >>::MAX_BUFFER_SIZE];
    const EVENT_BUFFER: Self::EventBuffer = [0u8; <Self as ::ridl_rt::contract::Sizes<
        ::ridl_rt::encoding::Proto3,
    >>::EVENT_SOURCE_BUFFER_SIZE];
}
#[doc(hidden)]
pub struct PanelDim;
impl ::ridl_rt::contract::Interaction for PanelDim {
    type Iface = Panel;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Panel as ::ridl_rt::contract::Interface>::MEMBERS[0];
    const ROW: ::core::primitive::usize = 0;
}
impl ::ridl_rt::contract::Command for PanelDim {
    type Args = Level;
    fn require(_args: &Self::Args) -> ::core::result::Result<(), ()> {
        ::core::result::Result::Ok(())
    }
}
#[doc(hidden)]
pub struct PanelGlow;
impl ::ridl_rt::contract::Interaction for PanelGlow {
    type Iface = Panel;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Panel as ::ridl_rt::contract::Interface>::MEMBERS[1];
    const ROW: ::core::primitive::usize = 1;
}
impl ::ridl_rt::contract::Query for PanelGlow {
    type Args = Level;
    type Reply = Level;
    fn require(_args: &Self::Args) -> ::core::result::Result<(), ()> {
        ::core::result::Result::Ok(())
    }
    fn ensure(
        _args: &Self::Args,
        _reply: &Self::Reply,
    ) -> ::core::result::Result<(), ()> {
        ::core::result::Result::Ok(())
    }
}
#[doc(hidden)]
pub struct PanelWidget;
impl ::ridl_rt::contract::NestedMember for PanelWidget {
    type Outer = Panel;
    type Iface = Widget;
    const INSTANCES: &'static [::ridl_rt::contract::InterfaceNo] = &[
        ::ridl_rt::contract::InterfaceNo(2),
    ];
}
/// One widget of a screen.
///
///The generated interaction face of interface `Widget`.
#[allow(clippy::module_inception)]
pub mod widget {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct SetLevelCorrelation(pub ::ridl_rt::port::Correlation);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct ReadCorrelation(pub ::ridl_rt::port::Correlation);
    #[track_caller]
    fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
        let expected = <super::Widget as ::ridl_rt::contract::Interface>::CATALOG;
        if *found != *expected {
            ::core::panic!(
                "the face of interface `Widget` was generated from catalog {:?}, but the port is attached to catalog {:?}",
                expected, found
            );
        }
    }
    ///Starts delivery of one event of interface `Widget`: one method per event, implemented by `Client` and by `blocking::Client`. A trait rather than inherent methods so that a member of the interface may be named `subscribe<Event>`; `prelude` brings it into scope anonymously.
    pub trait Subscribe {
        ///Starts delivery of event `moved`.
        fn subscribe_moved(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::SubscribeError>;
    }
    ///The consumer face of interface `Widget`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `next_event` is `ridl_rt::face::Events`'s and `subscribe_<event>` is this module's `Subscribe`'s, all in scope through `prelude`.
    pub struct Client<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > {
        port: P,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > Client<P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        /// The widget's level.
        ///
        ///Reads signal `level` and returns its value with the provenance, the freshness and the envelope the runtime resolved. Before the first publication, and when the channel is invalidated with no prior publication, there is no payload to check and the value is the channel's init value, under `Provenance::Init` or `Provenance::Invalid(Cause::Declared)` respectively (ridl §4.4, §4.5). A payload that fails its check is reported as `Provenance::Invalid` with the detection; the runtime keeps the last good value, or the init value when there is none (`SignalReader::check_with`).
        ///
        /// # Rules
        ///
        /// - period 10000 us
        pub fn level(
            &self,
        ) -> ::core::result::Result<
            ::ridl_rt::sample::Sample<super::Level>,
            ::ridl_rt::port::ReadError,
        > {
            let mut __buf = <super::Level as ::ridl_rt::payload::Payload<
                P::Encoding,
            >>::BUFFER;
            let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
                &mut __buf,
            );
            let raw = self
                .port
                .read(self.iface, ::ridl_rt::contract::Ordinal(1u32), buf)?;
            let (value, provenance) = match raw.provenance {
                ::ridl_rt::sample::Provenance::Init
                | ::ridl_rt::sample::Provenance::Invalid(_) if raw.len == 0 => {
                    (
                        <super::WidgetLevel as ::ridl_rt::contract::Signal>::init(),
                        raw.provenance,
                    )
                }
                _ => {
                    match ::ridl_rt::payload::Ref::<
                        super::Level,
                        P::Encoding,
                    >::verify(&buf[..raw.len]) {
                        Ok(checked) => (checked.decode(), raw.provenance),
                        Err(error) => {
                            (
                                <super::WidgetLevel as ::ridl_rt::contract::Signal>::init(),
                                ::ridl_rt::sample::Provenance::Invalid(
                                    ::ridl_rt::sample::Cause::Detected(
                                        match error {
                                            ::ridl_rt::payload::VerifyError::Contract(violation) => {
                                                ::ridl_rt::sample::Detection::InvalidValue(violation)
                                            }
                                            _ => ::ridl_rt::sample::Detection::Corrupt,
                                        },
                                    ),
                                ),
                            )
                        }
                    }
                }
            };
            Ok(::ridl_rt::sample::Sample {
                value,
                provenance,
                freshness: raw.freshness,
                envelope: raw.envelope,
            })
        }
        /// Sets the widget's level.
        ///
        /// Sends command `setLevel` and returns its future. The call is sent when this method runs, not when the future is first polled, and the future resolves on the outcome. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 50000 us
        ///
        /// # Parameters
        ///
        /// - `level`
        ///   - range 0 ..= 100
        pub fn set_level(&mut self, level: super::Level) -> SetLevelCall<'_, P> {
            let __arg = level;
            let deadline = <super::WidgetSetLevel as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.now().0.saturating_add(max.0),
                ));
            let phase = match send_set_level(&mut self.port, self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            &mut self.port,
                            correlation.0,
                            deadline,
                        );
                    }
                    SetLevelPhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => SetLevelPhase::Unsent(__arg),
                Err(error) => SetLevelPhase::Failed(error),
            };
            SetLevelCall {
                port: &mut self.port,
                iface: self.iface,
                phase,
                deadline,
            }
        }
        /// Reads three levels at `at`.
        ///
        /// Sends query `read` and returns its future. The call is sent when this method runs, not when the future is first polled, and the future resolves on the outcome. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 200000 us
        ///
        /// # Parameters
        ///
        /// - `at`
        ///   - range 0 ..= 100
        pub fn read(&mut self, at: super::Level) -> ReadCall<'_, P> {
            let __arg = at;
            let deadline = <super::WidgetRead as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.now().0.saturating_add(max.0),
                ));
            let phase = match send_read(&mut self.port, self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            &mut self.port,
                            correlation.0,
                            deadline,
                        );
                    }
                    ReadPhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => ReadPhase::Unsent(__arg),
                Err(error) => ReadPhase::Failed(error),
            };
            ReadCall {
                port: &mut self.port,
                iface: self.iface,
                phase,
                deadline,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > Client<P> {
        #[allow(dead_code)]
        pub(crate) fn __ridl_view(
            port: P,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) -> Self {
            Client { port, iface }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Bind for Client<P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Port = P;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Widget as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Widget` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: P) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            <super::Widget as __ridl_face::__RidlFace<
                P::Encoding,
            >>::register_checks(
                &port,
                <super::Widget as ::ridl_rt::contract::Interface>::NUMBER,
            );
            Client {
                port,
                iface: <super::Widget as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Interface = super::Widget;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
    {}
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Events for Client<P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Next<'a> = NextEvent<'a, P> where Self: 'a;
        /// Takes the next occurrence of any subscribed event of interface `Widget`, routed to its variant by ordinal, as a future: it resolves when an occurrence is waiting and is `Pending` while none is. One method serves every event, because the payload type is not known until the occurrence's ordinal is read. The future holds this client's port until it is dropped.
        ///
        /// The interface number is checked before the ordinal, for the reason `serve` checks it: a port is attached to a whole catalog, ordinals restart at 1 in each interface, and an occurrence of a sibling interface at the same ordinal would otherwise be decoded as this interface's payload. Such an occurrence is reported as `Contract::UnknownInteraction`; `EventSource::next` has already consumed it, so this face cannot hand it back to the interface it belongs to. Subscribe on a port this interface owns.
        fn next_event(&mut self) -> NextEvent<'_, P> {
            NextEvent {
                port: &mut self.port,
                iface: self.iface,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > Subscribe for Client<P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        /// The widget moved.
        ///
        ///Starts delivery of event `moved`.
        ///
        /// # Rules
        ///
        /// - interval 100000 ..= 1000000 us
        fn subscribe_moved(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::SubscribeError> {
            self.port.subscribe(self.iface, &[::ridl_rt::contract::Ordinal(2u32)])
        }
    }
    ///One occurrence of an event of interface `Widget`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Event {
        ///An occurrence of event `moved`.
        Moved(::ridl_rt::sample::Occurrence<super::Pair>),
    }
    ///The future of command `setLevel`, returned by `Client::set_level`. It resolves to the delivery acknowledgment: `Ok(())`, or the outcome the provider settled; to `ClientError::Send` when the call was not sent, including `SendError::Busy` when no slot was free within the call's bound; and, once the call was sent, only to the outcome the port returns. The future hands the call's deadline to the port with `Caller::expire_at` when it sends, and the port decides when the call is lost and which expired outcome it then returns. Each poll registers its interest, reads the port once, and returns. Dropping the future while it waits for its outcome calls `Caller::forget` on the call; a future that has taken its outcome has already done so. Polling it again after it resolved panics.
    #[must_use = "the command was sent, or waits for a slot; its outcome is taken only when the future is polled"]
    pub struct SetLevelCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: SetLevelPhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum SetLevelPhase {
        Unsent(super::Level),
        Waiting(SetLevelCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > SetLevelCall<'_, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn expired(&self) -> bool {
            self.deadline.is_some_and(|deadline| self.port.now() > deadline)
        }
        #[cfg(feature = "std")]
        fn sent(&self) -> bool {
            matches!(self.phase, SetLevelPhase::Waiting(_))
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for SetLevelCall<'_, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<(), ::ridl_rt::error::ClientError>;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, SetLevelPhase::Done) {
                    SetLevelPhase::Done => {
                        panic!("`SetLevelCall` polled after completion")
                    }
                    SetLevelPhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    SetLevelPhase::Unsent(__arg) => {
                        if this.expired() {
                            return ::core::task::Poll::Ready(
                                Err(
                                    ::ridl_rt::error::ClientError::Send(
                                        ::ridl_rt::port::SendError::Busy,
                                    ),
                                ),
                            );
                        }
                        this.port.wake_on(::ridl_rt::port::Interest::Slot, cx.waker());
                        match send_set_level(&mut *this.port, this.iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = this.deadline {
                                    this.port.expire_at(correlation.0, deadline);
                                }
                                this.phase = SetLevelPhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = SetLevelPhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    SetLevelPhase::Waiting(correlation) => {
                        this.port
                            .wake_on(
                                ::ridl_rt::port::Interest::Outcome(correlation.0),
                                cx.waker(),
                            );
                        let outcome = match poll_set_level_ack(
                            &mut *this.port,
                            correlation,
                        ) {
                            Some(outcome) => {
                                outcome.map_err(::ridl_rt::error::ClientError::Call)
                            }
                            None => {
                                this.phase = SetLevelPhase::Waiting(correlation);
                                return ::core::task::Poll::Pending;
                            }
                        };
                        this.port.forget(correlation.0);
                        return ::core::task::Poll::Ready(outcome);
                    }
                }
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::ops::Drop for SetLevelCall<'_, P> {
        fn drop(&mut self) {
            if let SetLevelPhase::Waiting(correlation) = &self.phase {
                self.port.forget(correlation.0);
            }
        }
    }
    ///The future of query `read`, returned by `Client::read`. It resolves to the decoded reply, or the outcome the provider settled; to `ClientError::Send` when the call was not sent, including `SendError::Busy` when no slot was free within the call's bound; and, once the call was sent, only to the outcome the port returns. The future hands the call's deadline to the port with `Caller::expire_at` when it sends, and the port decides when the call is lost and which expired outcome it then returns. Each poll registers its interest, reads the port once, and returns. Dropping the future while it waits for its outcome calls `Caller::forget` on the call; a future that has taken its outcome has already done so. Polling it again after it resolved panics.
    #[must_use = "the query was sent, or waits for a slot; its outcome is taken only when the future is polled"]
    pub struct ReadCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: ReadPhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum ReadPhase {
        Unsent(super::Level),
        Waiting(ReadCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ReadCall<'_, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn expired(&self) -> bool {
            self.deadline.is_some_and(|deadline| self.port.now() > deadline)
        }
        #[cfg(feature = "std")]
        fn sent(&self) -> bool {
            matches!(self.phase, ReadPhase::Waiting(_))
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for ReadCall<'_, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<super::Pair, ::ridl_rt::error::ClientError>;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, ReadPhase::Done) {
                    ReadPhase::Done => panic!("`ReadCall` polled after completion"),
                    ReadPhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    ReadPhase::Unsent(__arg) => {
                        if this.expired() {
                            return ::core::task::Poll::Ready(
                                Err(
                                    ::ridl_rt::error::ClientError::Send(
                                        ::ridl_rt::port::SendError::Busy,
                                    ),
                                ),
                            );
                        }
                        this.port.wake_on(::ridl_rt::port::Interest::Slot, cx.waker());
                        match send_read(&mut *this.port, this.iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = this.deadline {
                                    this.port.expire_at(correlation.0, deadline);
                                }
                                this.phase = ReadPhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = ReadPhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    ReadPhase::Waiting(correlation) => {
                        this.port
                            .wake_on(
                                ::ridl_rt::port::Interest::Outcome(correlation.0),
                                cx.waker(),
                            );
                        let outcome = match poll_read_reply(
                            &mut *this.port,
                            correlation,
                        ) {
                            Ok(Some(outcome)) => {
                                outcome.map_err(::ridl_rt::error::ClientError::Call)
                            }
                            Err(error) => Err(::ridl_rt::error::ClientError::Read(error)),
                            Ok(None) => {
                                this.phase = ReadPhase::Waiting(correlation);
                                return ::core::task::Poll::Pending;
                            }
                        };
                        this.port.forget(correlation.0);
                        return ::core::task::Poll::Ready(outcome);
                    }
                }
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::ops::Drop for ReadCall<'_, P> {
        fn drop(&mut self) {
            if let ReadPhase::Waiting(correlation) = &self.phase {
                self.port.forget(correlation.0);
            }
        }
    }
    ///The future of `ridl_rt::face::Events::next_event` on the `Client` of interface `Widget`. Each poll registers its interest in the interface's events, reads the queue once, and returns: an occurrence resolves it, and a read failure resolves it with that failure. It can be polled again after it resolved, for the next occurrence.
    #[must_use = "an occurrence is taken only when the future is polled"]
    pub struct NextEvent<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for NextEvent<'_, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<Event, ::ridl_rt::port::ReadError>;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            this.port.wake_on(::ridl_rt::port::Interest::Event(this.iface), cx.waker());
            match poll_next_event(&mut *this.port, this.iface) {
                Ok(Some(event)) => ::core::task::Poll::Ready(Ok(event)),
                Ok(None) => ::core::task::Poll::Pending,
                Err(error) => ::core::task::Poll::Ready(Err(error)),
            }
        }
    }
    pub(crate) fn send_set_level<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        level: &super::Level,
    ) -> ::core::result::Result<SetLevelCorrelation, ::ridl_rt::port::SendError>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = level;
        <super::WidgetSetLevel as ::ridl_rt::contract::Command>::require(__arg)
            .map_err(|()| {
                ::ridl_rt::port::SendError::Contract(
                    ::ridl_rt::error::Contract::PreconditionFailed,
                )
            })?;
        let mut __buf = <super::Level as ::ridl_rt::payload::Payload<
            P::Encoding,
        >>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let bytes = match ::ridl_rt::payload::Ref::<
            super::Level,
            P::Encoding,
        >::encode(__arg, buf) {
            Ok(encoded) => encoded.bytes(),
            Err(::ridl_rt::payload::EncodeError::Contract(__violation)) => {
                return ::core::result::Result::Err(
                    ::ridl_rt::port::SendError::Contract(
                        ::ridl_rt::error::Contract::InvalidValue(__violation),
                    ),
                );
            }
            Err(::ridl_rt::payload::EncodeError::Capacity { needed, available }) => {
                unreachable!(
                    "encoding `Level` needs {} bytes and the argument buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                    needed, available
                )
            }
            Err(_) => unreachable!("encoding `Level` failed"),
        };
        __port
            .command(
                __iface,
                ::ridl_rt::contract::Ordinal(3u32),
                bytes,
                ::core::option::Option::None,
            )
            .map(SetLevelCorrelation)
    }
    pub(crate) fn poll_set_level_ack<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller,
    >(
        port: &mut P,
        correlation: SetLevelCorrelation,
    ) -> ::core::option::Option<::core::result::Result<(), ::ridl_rt::error::CallError>>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        port.ack(correlation.0)
    }
    pub(crate) fn send_read<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        at: &super::Level,
    ) -> ::core::result::Result<ReadCorrelation, ::ridl_rt::port::SendError>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = at;
        <super::WidgetRead as ::ridl_rt::contract::Query>::require(__arg)
            .map_err(|()| {
                ::ridl_rt::port::SendError::Contract(
                    ::ridl_rt::error::Contract::PreconditionFailed,
                )
            })?;
        let mut __buf = <super::Level as ::ridl_rt::payload::Payload<
            P::Encoding,
        >>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let bytes = match ::ridl_rt::payload::Ref::<
            super::Level,
            P::Encoding,
        >::encode(__arg, buf) {
            Ok(encoded) => encoded.bytes(),
            Err(::ridl_rt::payload::EncodeError::Contract(__violation)) => {
                return ::core::result::Result::Err(
                    ::ridl_rt::port::SendError::Contract(
                        ::ridl_rt::error::Contract::InvalidValue(__violation),
                    ),
                );
            }
            Err(::ridl_rt::payload::EncodeError::Capacity { needed, available }) => {
                unreachable!(
                    "encoding `Level` needs {} bytes and the argument buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                    needed, available
                )
            }
            Err(_) => unreachable!("encoding `Level` failed"),
        };
        __port
            .query(
                __iface,
                ::ridl_rt::contract::Ordinal(4u32),
                bytes,
                ::core::option::Option::None,
            )
            .map(ReadCorrelation)
    }
    pub(crate) fn poll_read_reply<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        port: &mut P,
        correlation: ReadCorrelation,
    ) -> ::core::result::Result<
        ::core::option::Option<
            ::core::result::Result<super::Pair, ::ridl_rt::error::CallError>,
        >,
        ::ridl_rt::port::ReadError,
    >
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let mut __buf = <super::Pair as ::ridl_rt::payload::Payload<
            P::Encoding,
        >>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        match port.reply(correlation.0, buf)? {
            None => Ok(None),
            Some(Err(error)) => Ok(Some(Err(error))),
            Some(Ok(len)) => {
                Ok(
                    Some(
                        match ::ridl_rt::payload::Ref::<
                            super::Pair,
                            P::Encoding,
                        >::verify(&buf[..len]) {
                            Ok(checked) => Ok(checked.decode()),
                            Err(::ridl_rt::payload::VerifyError::Contract(violation)) => {
                                Err(
                                    ::ridl_rt::error::CallError::Contract(
                                        ::ridl_rt::error::Contract::InvalidValue(violation),
                                    ),
                                )
                            }
                            Err(_) => {
                                Err(
                                    ::ridl_rt::error::CallError::Transport(
                                        ::ridl_rt::error::Transport::Corrupt,
                                    ),
                                )
                            }
                        },
                    ),
                )
            }
        }
    }
    pub(crate) fn poll_next_event<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource,
    >(
        port: &mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
    ) -> ::core::result::Result<
        ::core::option::Option<Event>,
        ::ridl_rt::port::ReadError,
    >
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let mut __buf = <super::Widget as ::ridl_rt::contract::Sizes<
            P::Encoding,
        >>::EVENT_BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let Some(occurrence) = port.next(buf)? else {
            return Ok(None);
        };
        if occurrence.iface != iface {
            return Err(
                ::ridl_rt::port::ReadError::Contract(
                    ::ridl_rt::error::Contract::UnknownInteraction,
                ),
            );
        }
        <super::Widget as __ridl_face::__RidlFace<
            P::Encoding,
        >>::decode_event(&occurrence, &buf[..occurrence.len])
            .map(Some)
    }
    ///Stages the invalid state of one signal of interface `Widget`: one method per signal, implemented by `Publisher`. A trait rather than inherent methods so that a member of the interface may be named `invalidate<Signal>`; `prelude` brings it into scope anonymously.
    pub trait Invalidate {
        ///Stages the invalid state for signal `level`, with `Cause::Declared`. It is published by `commit`.
        fn invalidate_level(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError>;
    }
    ///The provider face of interface `Widget`'s signals and events. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `commit` is `ridl_rt::face::Publish`'s and `invalidate_<signal>` is this module's `Invalidate`'s, all in scope through `prelude`.
    pub struct Publisher<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > {
        port: W,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > Publisher<W>
    where
        super::Widget: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        /// The widget's level.
        ///
        ///Stages a new value for signal `level`. It is published by `commit`.
        ///
        /// # Rules
        ///
        /// - period 10000 us
        pub fn level(
            &mut self,
            value: super::Level,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError> {
            let mut __buf = <super::Level as ::ridl_rt::payload::Payload<
                W::Encoding,
            >>::BUFFER;
            let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
                &mut __buf,
            );
            let bytes = match ::ridl_rt::payload::Ref::<
                super::Level,
                W::Encoding,
            >::encode(&value, buf) {
                Ok(encoded) => encoded.bytes(),
                Err(::ridl_rt::payload::EncodeError::Contract(__violation)) => {
                    return ::core::result::Result::Err(
                        ::ridl_rt::port::WriteError::Contract(
                            ::ridl_rt::error::Contract::InvalidValue(__violation),
                        ),
                    );
                }
                Err(::ridl_rt::payload::EncodeError::Capacity { needed, available }) => {
                    unreachable!(
                        "encoding `Level` needs {} bytes and the payload buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                        needed, available
                    )
                }
                Err(_) => unreachable!("encoding `Level` failed"),
            };
            self.port.set(self.iface, ::ridl_rt::contract::Ordinal(1u32), bytes)
        }
        /// The widget moved.
        ///
        ///Raises one occurrence of event `moved`.
        ///
        /// # Rules
        ///
        /// - interval 100000 ..= 1000000 us
        pub fn moved(
            &mut self,
            value: super::Pair,
        ) -> ::core::result::Result<(), ::ridl_rt::port::RaiseError> {
            let mut __buf = <super::Pair as ::ridl_rt::payload::Payload<
                W::Encoding,
            >>::BUFFER;
            let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
                &mut __buf,
            );
            let bytes = match ::ridl_rt::payload::Ref::<
                super::Pair,
                W::Encoding,
            >::encode(&value, buf) {
                Ok(encoded) => encoded.bytes(),
                Err(::ridl_rt::payload::EncodeError::Contract(__violation)) => {
                    return ::core::result::Result::Err(
                        ::ridl_rt::port::RaiseError::Contract(
                            ::ridl_rt::error::Contract::InvalidValue(__violation),
                        ),
                    );
                }
                Err(::ridl_rt::payload::EncodeError::Capacity { needed, available }) => {
                    unreachable!(
                        "encoding `Pair` needs {} bytes and the payload buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                        needed, available
                    )
                }
                Err(_) => unreachable!("encoding `Pair` failed"),
            };
            self.port
                .raise(
                    self.iface,
                    ::ridl_rt::contract::Ordinal(2u32),
                    bytes,
                    ::core::option::Option::None,
                )
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > Publisher<W> {
        #[allow(dead_code)]
        pub(crate) fn __ridl_view(
            port: W,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) -> Self {
            Publisher { port, iface }
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > ::ridl_rt::face::Bind for Publisher<W>
    where
        super::Widget: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        type Port = W;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Widget as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Widget` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: W) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            Publisher {
                port,
                iface: <super::Widget as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > ::ridl_rt::face::Face for Publisher<W>
    where
        super::Widget: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        type Interface = super::Widget;
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > ::ridl_rt::face::ProviderFace for Publisher<W>
    where
        super::Widget: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<W::Encoding>,
    {}
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > ::ridl_rt::face::Publish for Publisher<W>
    where
        super::Widget: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        /// Publishes the staged signal changes: every change staged
        /// through this publisher and through each of its views when
        /// this is the publisher of its interface, and only the
        /// changes staged under this instance's interface number
        /// when this is the view of one instance.
        fn commit(&mut self) {
            if self.iface == <super::Widget as ::ridl_rt::contract::Interface>::NUMBER {
                self.port.commit()
            } else {
                self.port.commit_interface(self.iface)
            }
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > Invalidate for Publisher<W>
    where
        super::Widget: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        fn invalidate_level(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError> {
            self.port.invalidate(self.iface, ::ridl_rt::contract::Ordinal(1u32))
        }
    }
    /// What an application implements to serve interface `Widget`'s calls.
    ///
    /// An argument is taken by reference because `serve` reads it again when it evaluates a query's `ensure` clauses.
    pub trait Provider {
        /// Sets the widget's level.
        ///
        ///Serves command `setLevel`. It returns nothing: a command has no failure the application reports (ridl §6.1). Arguments that break their typl constraints or the `require` clauses never reach it.
        ///
        /// # Rules
        ///
        /// - response within 50000 us
        ///
        /// # Parameters
        ///
        /// - `level`
        ///   - range 0 ..= 100
        fn set_level(&mut self, level: &super::Level);
        /// Reads three levels at `at`.
        ///
        ///Serves query `read`. A reply that breaks an `ensure` clause is discarded by `serve`, which settles `ContractBroken` instead.
        ///
        /// # Rules
        ///
        /// - response within 200000 us
        ///
        /// # Parameters
        ///
        /// - `at`
        ///   - range 0 ..= 100
        fn read(&mut self, at: &super::Level) -> super::Pair;
    }
    pub(crate) fn dispatch<H, P>(
        h: &mut H,
        p: &mut P,
        buf: &mut [u8],
        budget: &mut usize,
    ) -> ::core::result::Result<usize, ::ridl_rt::port::ReadError>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler,
        P: Provider,
        super::Widget: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        if buf.len()
            < <super::Widget as ::ridl_rt::contract::Sizes<H::Encoding>>::MAX_BUFFER_SIZE
        {
            return Ok(0);
        }
        let mut settled = 0usize;
        while *budget > 0 {
            let settlement = match h.next_claim(buf) {
                Ok(None) => break,
                Err(::ridl_rt::port::ReadError::ShortClaim { claim, .. }) => {
                    let settlement = h
                        .settle(
                            claim,
                            Err(
                                ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Corrupt,
                                ),
                            ),
                        );
                    if settlement.is_err() {
                        return Ok(settled);
                    }
                    settlement
                }
                Err(error) => return Err(error),
                Ok(Some(claim)) => {
                    if claim.iface
                        != <super::Widget as ::ridl_rt::contract::Interface>::NUMBER
                    {
                        h.settle(
                            claim.id,
                            Err(
                                ::ridl_rt::error::CallError::Contract(
                                    ::ridl_rt::error::Contract::UnknownInteraction,
                                ),
                            ),
                        )
                    } else {
                        <super::Widget as __ridl_face::__RidlFace<
                            H::Encoding,
                        >>::dispatch_claim(h, p, &claim, buf)
                    }
                }
            };
            *budget -= 1;
            if settlement.is_ok() {
                settled += 1;
            }
        }
        Ok(settled)
    }
    const SERVE_BUDGET: usize = 32;
    /// Serves interface `Widget`'s commands and queries with `p`, over the handler port `h`, and returns the future that does the serving. `Handler::serve` is called with the interface's command and query ordinals when this function runs; a refusal is a future that is ready with `ProviderError::Serve`. Each poll of the future registers its interest in the interface's claims, then takes and settles the claims the handler has, at most 32 in one poll, so that one poll does not hold a single-threaded executor while callers keep sending. A poll that took 32 claims wakes the future's waker and is `Pending`, so the executor polls it again after other tasks have run; a poll that found no claim left before 32 is `Pending` without waking it. Under `ridl_rt::task::noop_waker` that wake is discarded, so a frame loop that polls the future once per frame settles at most 32 claims per frame; a frame loop that polls with `ridl_rt::task::flag_waker` polls again while its flag was set, up to the loop's own limit of polls per frame. The future resolves only when the handler port fails, to `ProviderError::Claim`; every claim settled before the failure stays settled. `h` is held by value and `p` by `&mut` until the future is dropped.
    ///
    /// # Panics
    ///
    /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before `Handler::serve` is called. A program that must not panic makes the same comparison first, `h.catalog() == <Widget as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Widget` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
    #[track_caller]
    pub fn serve<H, P>(mut h: H, p: &mut P) -> Serve<'_, H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
        super::Widget: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        check_catalog(::ridl_rt::port::Attached::catalog(&h));
        let state = match h
            .serve(
                <super::Widget as ::ridl_rt::contract::Interface>::NUMBER,
                &[::ridl_rt::contract::Ordinal(3u32), ::ridl_rt::contract::Ordinal(4u32)],
            )
        {
            Ok(()) => ServeState::Serving,
            Err(error) => ServeState::Refused(error),
        };
        Serve {
            handler: h,
            provider: p,
            buf: <super::Widget as ::ridl_rt::contract::Sizes<
                H::Encoding,
            >>::CLAIM_BUFFER,
            state,
        }
    }
    ///The future `serve` returns over interface `Widget`. It holds the handler, the provider, and the claim buffer of `<Widget as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the encoding the handler port carries. It never resolves to `Ok`, and polling it again after it resolved panics.
    #[must_use = "claims are served only while the future is polled"]
    pub struct Serve<
        'a,
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    >
    where
        super::Widget: ::ridl_rt::contract::Sizes<H::Encoding>,
    {
        handler: H,
        provider: &'a mut P,
        buf: <super::Widget as ::ridl_rt::contract::Sizes<H::Encoding>>::ClaimBuffer,
        state: ServeState,
    }
    #[derive(Clone, Copy)]
    enum ServeState {
        Refused(::ridl_rt::port::ServeError),
        Serving,
        Done,
    }
    /// `Unpin` whatever `H` is: nothing in the future is pinned, and a
    /// frame loop that stores it in its own state polls it through
    /// `Pin::new`.
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    > ::core::marker::Unpin for Serve<'_, H, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<H::Encoding>,
    {}
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    > ::core::future::Future for Serve<'_, H, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Pair: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        type Output = ::core::result::Result<
            ::core::convert::Infallible,
            ::ridl_rt::error::ProviderError,
        >;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            match this.state {
                ServeState::Done => panic!("`Serve` polled after completion"),
                ServeState::Refused(error) => {
                    this.state = ServeState::Done;
                    ::core::task::Poll::Ready(
                        Err(::ridl_rt::error::ProviderError::Serve(error)),
                    )
                }
                ServeState::Serving => {
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Widget as ::ridl_rt::contract::Interface>::NUMBER,
                            ),
                            cx.waker(),
                        );
                    let mut budget = SERVE_BUDGET;
                    match dispatch(
                        &mut this.handler,
                        &mut *this.provider,
                        ::core::convert::AsMut::as_mut(&mut this.buf),
                        &mut budget,
                    ) {
                        Ok(_) => {
                            if budget == 0 {
                                cx.waker().wake_by_ref();
                            }
                            ::core::task::Poll::Pending
                        }
                        Err(error) => {
                            this.state = ServeState::Done;
                            ::core::task::Poll::Ready(
                                Err(::ridl_rt::error::ProviderError::Claim(error)),
                            )
                        }
                    }
                }
            }
        }
    }
    pub(crate) mod __ridl_face {
        pub trait __RidlFace<E: ::ridl_rt::encoding::Encoding> {
            fn register_checks<P: ::ridl_rt::port::SignalReader>(
                port: &P,
                iface: ::ridl_rt::contract::InterfaceNo,
            );
            fn decode_event(
                occurrence: &::ridl_rt::port::RawOccurrence,
                bytes: &[u8],
            ) -> ::core::result::Result<super::Event, ::ridl_rt::port::ReadError>;
            fn dispatch_claim<H, Pr: super::Provider>(
                h: &mut H,
                p: &mut Pr,
                claim: &::ridl_rt::port::Claim,
                buf: &mut [u8],
            ) -> ::core::result::Result<(), ::ridl_rt::port::SettleError>
            where
                H: ::ridl_rt::port::Handler + ::ridl_rt::port::Encoded<Encoding = E>;
        }
    }
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Widget
    where
        super::Widget: ::ridl_rt::contract::Sizes<E>,
        super::Level: ::ridl_rt::payload::Payload<E>,
        super::Pair: ::ridl_rt::payload::Payload<E>,
    {
        fn register_checks<P: ::ridl_rt::port::SignalReader>(
            port: &P,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) {
            ::ridl_rt::port::SignalReader::check_with(
                port,
                iface,
                ::ridl_rt::contract::Ordinal(1u32),
                ::ridl_rt::payload::check::<super::Level, E>,
            );
        }
        fn decode_event(
            occurrence: &::ridl_rt::port::RawOccurrence,
            bytes: &[u8],
        ) -> ::core::result::Result<Event, ::ridl_rt::port::ReadError> {
            match occurrence.ord {
                ::ridl_rt::contract::Ordinal(2u32) => {
                    Ok(
                        Event::Moved(::ridl_rt::sample::Occurrence {
                            payload: match ::ridl_rt::payload::Ref::<
                                super::Pair,
                                E,
                            >::verify(bytes) {
                                Ok(checked) => Ok(checked.decode()),
                                Err(
                                    ::ridl_rt::payload::VerifyError::Contract(violation),
                                ) => {
                                    Err(::ridl_rt::sample::Detection::InvalidValue(violation))
                                }
                                Err(_) => Err(::ridl_rt::sample::Detection::Corrupt),
                            },
                            envelope: occurrence.envelope,
                        }),
                    )
                }
                _ => {
                    Err(
                        ::ridl_rt::port::ReadError::Contract(
                            ::ridl_rt::error::Contract::UnknownInteraction,
                        ),
                    )
                }
            }
        }
        fn dispatch_claim<H, Pr: Provider>(
            h: &mut H,
            p: &mut Pr,
            claim: &::ridl_rt::port::Claim,
            buf: &mut [u8],
        ) -> ::core::result::Result<(), ::ridl_rt::port::SettleError>
        where
            H: ::ridl_rt::port::Handler + ::ridl_rt::port::Encoded<Encoding = E>,
        {
            match claim.ord {
                ::ridl_rt::contract::Ordinal(3u32) => {
                    let decoded = match ::ridl_rt::payload::Ref::<
                        super::Level,
                        H::Encoding,
                    >::verify(&buf[..claim.len]) {
                        Ok(checked) => Ok(checked.decode()),
                        Err(::ridl_rt::payload::VerifyError::Structure(_)) => {
                            Err(
                                ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Corrupt,
                                ),
                            )
                        }
                        Err(::ridl_rt::payload::VerifyError::Contract(violation)) => {
                            Err(
                                ::ridl_rt::error::CallError::Contract(
                                    ::ridl_rt::error::Contract::InvalidValue(violation),
                                ),
                            )
                        }
                        Err(_) => {
                            Err(
                                ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Corrupt,
                                ),
                            )
                        }
                    };
                    match decoded {
                        Err(error) => h.settle(claim.id, Err(error)),
                        Ok(__arg) => {
                            match <super::WidgetSetLevel as ::ridl_rt::contract::Command>::require(
                                &__arg,
                            ) {
                                Err(()) => {
                                    h.settle(
                                        claim.id,
                                        Err(
                                            ::ridl_rt::error::CallError::Contract(
                                                ::ridl_rt::error::Contract::PreconditionFailed,
                                            ),
                                        ),
                                    )
                                }
                                Ok(()) => {
                                    let accepted = h.settle(claim.id, Ok(&[]));
                                    Provider::set_level(&mut *p, &__arg);
                                    accepted
                                }
                            }
                        }
                    }
                }
                ::ridl_rt::contract::Ordinal(4u32) => {
                    let decoded = match ::ridl_rt::payload::Ref::<
                        super::Level,
                        H::Encoding,
                    >::verify(&buf[..claim.len]) {
                        Ok(checked) => Ok(checked.decode()),
                        Err(::ridl_rt::payload::VerifyError::Structure(_)) => {
                            Err(
                                ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Corrupt,
                                ),
                            )
                        }
                        Err(::ridl_rt::payload::VerifyError::Contract(violation)) => {
                            Err(
                                ::ridl_rt::error::CallError::Contract(
                                    ::ridl_rt::error::Contract::InvalidValue(violation),
                                ),
                            )
                        }
                        Err(_) => {
                            Err(
                                ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Corrupt,
                                ),
                            )
                        }
                    };
                    match decoded {
                        Err(error) => h.settle(claim.id, Err(error)),
                        Ok(__arg) => {
                            match <super::WidgetRead as ::ridl_rt::contract::Query>::require(
                                &__arg,
                            ) {
                                Err(()) => {
                                    h.settle(
                                        claim.id,
                                        Err(
                                            ::ridl_rt::error::CallError::Contract(
                                                ::ridl_rt::error::Contract::PreconditionFailed,
                                            ),
                                        ),
                                    )
                                }
                                Ok(()) => {
                                    let reply = Provider::read(&mut *p, &__arg);
                                    match <super::WidgetRead as ::ridl_rt::contract::Query>::ensure(
                                        &__arg,
                                        &reply,
                                    ) {
                                        Err(()) => {
                                            h.settle(
                                                claim.id,
                                                Err(
                                                    ::ridl_rt::error::CallError::Contract(
                                                        ::ridl_rt::error::Contract::ContractBroken,
                                                    ),
                                                ),
                                            )
                                        }
                                        Ok(()) => {
                                            match ::ridl_rt::payload::Ref::<
                                                super::Pair,
                                                H::Encoding,
                                            >::encode(&reply, buf) {
                                                Ok(encoded) => {
                                                    let bytes = encoded.bytes();
                                                    match h.settle(claim.id, Ok(bytes)) {
                                                        Err(::ridl_rt::port::SettleError::TooLarge { .. }) => {
                                                            h.settle(
                                                                claim.id,
                                                                Err(
                                                                    ::ridl_rt::error::CallError::Transport(
                                                                        ::ridl_rt::error::Transport::Corrupt,
                                                                    ),
                                                                ),
                                                            )
                                                        }
                                                        settled => settled,
                                                    }
                                                }
                                                Err(
                                                    ::ridl_rt::payload::EncodeError::Contract(__violation),
                                                ) => {
                                                    h.settle(
                                                        claim.id,
                                                        Err(
                                                            ::ridl_rt::error::CallError::Contract(
                                                                ::ridl_rt::error::Contract::InvalidValue(__violation),
                                                            ),
                                                        ),
                                                    )
                                                }
                                                Err(
                                                    ::ridl_rt::payload::EncodeError::Capacity {
                                                        needed,
                                                        available,
                                                    },
                                                ) => {
                                                    unreachable!(
                                                        "encoding `Pair` needs {} bytes and the dispatch buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                                                        needed, available
                                                    )
                                                }
                                                Err(_) => unreachable!("encoding `Pair` failed"),
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                _ => {
                    h.settle(
                        claim.id,
                        Err(
                            ::ridl_rt::error::CallError::Contract(
                                ::ridl_rt::error::Contract::UnknownInteraction,
                            ),
                        ),
                    )
                }
            }
        }
    }
    ///The traits a consumer of interface `Widget`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `next_event`, `subscribe_<event>`, `commit`, `invalidate_<signal>`, `with_timeout`, `set_timeout` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
        pub use ::ridl_rt::face::Events;
        pub use super::Subscribe as _;
        pub use ::ridl_rt::face::Publish;
        pub use super::Invalidate as _;
        #[cfg(feature = "std")]
        pub use ::ridl_rt::face::Timeout;
    }
    ///The blocking face of interface `Widget`, under the crate's `std` feature: `Client`, and `serve` when the interface declares a command or a query, as `ridl_rt::task::block_on` over the async face's futures, each bounded by a timeout. What a call does is the future's; this module adds the thread's wait and the timeout.
    #[cfg(feature = "std")]
    pub mod blocking {
        fn __deadline_after(
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::option::Option<::std::time::Instant> {
            timeout.and_then(|timeout| ::std::time::Instant::now().checked_add(timeout))
        }
        ///The blocking consumer face of interface `Widget`: the async `Client` with a timeout, over the same ports. Every call is `ridl_rt::task::block_on` over the async call's future, so a call parks the calling thread until its outcome or this client's timeout. The port measures the bound of a sent call and ends the call with the expired outcome when it decides that the call is lost; a runtime that also wakes the waiter then ends a blocking call with no client timeout. `ridl-loopback` expires a call only when it is read and wakes nobody when its clock is advanced, so over it a call that no provider serves returns only at this client's timeout. The timeout is `None` until `with_timeout` or `set_timeout` sets it, and with none a call returns only with its outcome, or with the expired outcome of a port that decides the call is lost and wakes the waiter. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `with_timeout` and `set_timeout` are `ridl_rt::face::Timeout`'s, `next_event` is `ridl_rt::face::Events`'s and `subscribe_<event>` is the parent module's `Subscribe`'s, all in scope through the parent module's `prelude`.
        pub struct Client<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > {
            inner: super::Client<P>,
            timeout: ::core::option::Option<::std::time::Duration>,
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > Client<P>
        where
            super::super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            /// The widget's level.
            ///
            ///Reads signal `level`, as `Client::level` does: a read never waits.
            ///
            /// # Rules
            ///
            /// - period 10000 us
            pub fn level(
                &self,
            ) -> ::core::result::Result<
                ::ridl_rt::sample::Sample<super::super::Level>,
                ::ridl_rt::port::ReadError,
            > {
                super::Client::level(&self.inner)
            }
            /// Sets the widget's level.
            ///
            ///Sends command `setLevel` and waits for its outcome, as `block_on` over `Client::set_level`. At this client's timeout a call that was never sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, and one that was sent is `Transport::Undelivered`, which this client answers because its timeout ended the wait; the port may expire the call earlier, at the member's bound. Either way nothing is left waiting at the port.
            ///
            /// # Rules
            ///
            /// - response within 50000 us
            ///
            /// # Parameters
            ///
            /// - `level`
            ///   - range 0 ..= 100
            pub fn set_level(
                &mut self,
                level: super::super::Level,
            ) -> ::core::result::Result<(), ::ridl_rt::error::ClientError> {
                let __deadline = __deadline_after(self.timeout);
                let mut __call = super::Client::set_level(&mut self.inner, level);
                match ::ridl_rt::task::block_on(&mut __call, __deadline) {
                    Some(outcome) => outcome,
                    None if __call.sent() => {
                        Err(
                            ::ridl_rt::error::ClientError::Call(
                                ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Undelivered,
                                ),
                            ),
                        )
                    }
                    None => {
                        Err(
                            ::ridl_rt::error::ClientError::Send(
                                ::ridl_rt::port::SendError::Busy,
                            ),
                        )
                    }
                }
            }
            /// Reads three levels at `at`.
            ///
            ///Sends query `read` and waits for its outcome, as `block_on` over `Client::read`. At this client's timeout a call that was never sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, and one that was sent is `Transport::Timeout`, which this client answers because its timeout ended the wait; the port may expire the call earlier, at the member's bound. Either way nothing is left waiting at the port.
            ///
            /// # Rules
            ///
            /// - response within 200000 us
            ///
            /// # Parameters
            ///
            /// - `at`
            ///   - range 0 ..= 100
            pub fn read(
                &mut self,
                at: super::super::Level,
            ) -> ::core::result::Result<
                super::super::Pair,
                ::ridl_rt::error::ClientError,
            > {
                let __deadline = __deadline_after(self.timeout);
                let mut __call = super::Client::read(&mut self.inner, at);
                match ::ridl_rt::task::block_on(&mut __call, __deadline) {
                    Some(outcome) => outcome,
                    None if __call.sent() => {
                        Err(
                            ::ridl_rt::error::ClientError::Call(
                                ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Timeout,
                                ),
                            ),
                        )
                    }
                    None => {
                        Err(
                            ::ridl_rt::error::ClientError::Send(
                                ::ridl_rt::port::SendError::Busy,
                            ),
                        )
                    }
                }
            }
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > Client<P> {
            #[allow(dead_code)]
            pub(crate) fn __ridl_view(
                inner: super::Client<P>,
                timeout: ::core::option::Option<::std::time::Duration>,
            ) -> Self {
                Client { inner, timeout }
            }
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Bind for Client<P>
        where
            super::super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Port = P;
            /// Binds the face to a port, with no timeout. The port is held by value: pass a handle, or a `&mut` borrow of one.
            ///
            /// # Panics
            ///
            /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::Client`'s `new`. A program that must not panic makes the same comparison first, `port.catalog() == <Widget as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Widget` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
            #[track_caller]
            fn new(port: P) -> Self {
                Client {
                    inner: <super::Client<P> as ::ridl_rt::face::Bind>::new(port),
                    timeout: None,
                }
            }
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Face for Client<P>
        where
            super::super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Interface = super::super::Widget;
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::ConsumerFace for Client<P>
        where
            super::super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
        {}
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Timeout for Client<P>
        where
            super::super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            /// Sets the timeout every waiting method of this client is
            /// bounded by, and returns the client. A timeout shorter than a
            /// member's `max` is accepted, and ends the call first; a longer
            /// one ends an unserved call at `max` only on a runtime that
            /// expires the call at its deadline and wakes it.
            fn with_timeout(mut self, timeout: ::std::time::Duration) -> Self {
                self.timeout = Some(timeout);
                self
            }
            /// Sets or clears the timeout every waiting method of this
            /// client is bounded by.
            fn set_timeout(
                &mut self,
                timeout: ::core::option::Option<::std::time::Duration>,
            ) {
                self.timeout = timeout;
            }
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Events for Client<P>
        where
            super::super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Next<'a> = ::core::result::Result<
                ::core::option::Option<super::Event>,
                ::ridl_rt::port::ReadError,
            >
            where
                Self: 'a;
            ///Waits for the next occurrence of any subscribed event of interface `Widget` and returns it, routed to its variant by ordinal, or `Ok(None)` when this client's timeout passes first. With no timeout it returns only with an occurrence or a read failure. It is `block_on` over the async client's `ridl_rt::face::Events::next_event`.
            fn next_event(
                &mut self,
            ) -> ::core::result::Result<
                ::core::option::Option<super::Event>,
                ::ridl_rt::port::ReadError,
            > {
                let __deadline = __deadline_after(self.timeout);
                let mut __next = ::ridl_rt::face::Events::next_event(&mut self.inner);
                match ::ridl_rt::task::block_on(&mut __next, __deadline) {
                    Some(Ok(event)) => Ok(Some(event)),
                    Some(Err(error)) => Err(error),
                    None => Ok(None),
                }
            }
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > super::Subscribe for Client<P>
        where
            super::super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Pair: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            /// The widget moved.
            ///
            ///Starts delivery of event `moved`, as the async client's `Subscribe::subscribe_moved` does.
            ///
            /// # Rules
            ///
            /// - interval 100000 ..= 1000000 us
            fn subscribe_moved(
                &mut self,
            ) -> ::core::result::Result<(), ::ridl_rt::port::SubscribeError> {
                super::Subscribe::subscribe_moved(&mut self.inner)
            }
        }
        /// Serves interface `Widget`'s commands and queries with `p`, over the handler port `h`, on the calling thread, until the handler port fails or `timeout` passes: it is `block_on` over `serve`. A failure is returned as `serve`'s future resolves to it; the timeout is `Ok(())`, so a loop that also does other work can call this repeatedly. With `None` it returns only on a failure. `h` is dropped when this returns.
        ///
        /// # Panics
        ///
        /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::serve`. A program that must not panic makes the same comparison first, `h.catalog() == <Widget as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Widget` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        pub fn serve<H, P>(
            h: H,
            p: &mut P,
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::result::Result<(), ::ridl_rt::error::ProviderError>
        where
            H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
                + ::ridl_rt::port::Wakeable,
            P: super::Provider,
            super::super::Widget: ::ridl_rt::contract::Sizes<H::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Pair: ::ridl_rt::payload::Payload<H::Encoding>,
        {
            let __deadline = __deadline_after(timeout);
            let mut __serve = super::serve(h, p);
            match ::ridl_rt::task::block_on(&mut __serve, __deadline) {
                Some(Ok(never)) => match never {}
                Some(Err(error)) => Err(error),
                None => Ok(()),
            }
        }
    }
}
/// A screen with five indexed widgets and one named widget.
///
///The generated interaction face of interface `Screen`.
#[allow(clippy::module_inception)]
pub mod screen {
    #[track_caller]
    fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
        let expected = <super::Screen as ::ridl_rt::contract::Interface>::CATALOG;
        if *found != *expected {
            ::core::panic!(
                "the face of interface `Screen` was generated from catalog {:?}, but the port is attached to catalog {:?}",
                expected, found
            );
        }
    }
    ///Starts delivery of one event of interface `Screen`: one method per event, implemented by `Client` and by `blocking::Client`. A trait rather than inherent methods so that a member of the interface may be named `subscribe<Event>`; `prelude` brings it into scope anonymously.
    pub trait Subscribe {
        ///Starts delivery of event `dimmed`.
        fn subscribe_dimmed(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::SubscribeError>;
    }
    ///The consumer face of interface `Screen`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `next_event` is `ridl_rt::face::Events`'s and `subscribe_<event>` is this module's `Subscribe`'s, all in scope through `prelude`.
    pub struct Client<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > {
        port: ::core::cell::RefCell<P>,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > Client<P>
    where
        super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        /// The screen's brightness.
        ///
        ///Reads signal `brightness` and returns its value with the provenance, the freshness and the envelope the runtime resolved. Before the first publication, and when the channel is invalidated with no prior publication, there is no payload to check and the value is the channel's init value, under `Provenance::Init` or `Provenance::Invalid(Cause::Declared)` respectively (ridl §4.4, §4.5). A payload that fails its check is reported as `Provenance::Invalid` with the detection; the runtime keeps the last good value, or the init value when there is none (`SignalReader::check_with`).
        ///
        /// # Rules
        ///
        /// - period 10000 us
        pub fn brightness(
            &self,
        ) -> ::core::result::Result<
            ::ridl_rt::sample::Sample<super::Level>,
            ::ridl_rt::port::ReadError,
        > {
            let mut __buf = <super::Level as ::ridl_rt::payload::Payload<
                P::Encoding,
            >>::BUFFER;
            let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
                &mut __buf,
            );
            let raw = self
                .port
                .borrow()
                .read(self.iface, ::ridl_rt::contract::Ordinal(1u32), buf)?;
            let (value, provenance) = match raw.provenance {
                ::ridl_rt::sample::Provenance::Init
                | ::ridl_rt::sample::Provenance::Invalid(_) if raw.len == 0 => {
                    (
                        <super::ScreenBrightness as ::ridl_rt::contract::Signal>::init(),
                        raw.provenance,
                    )
                }
                _ => {
                    match ::ridl_rt::payload::Ref::<
                        super::Level,
                        P::Encoding,
                    >::verify(&buf[..raw.len]) {
                        Ok(checked) => (checked.decode(), raw.provenance),
                        Err(error) => {
                            (
                                <super::ScreenBrightness as ::ridl_rt::contract::Signal>::init(),
                                ::ridl_rt::sample::Provenance::Invalid(
                                    ::ridl_rt::sample::Cause::Detected(
                                        match error {
                                            ::ridl_rt::payload::VerifyError::Contract(violation) => {
                                                ::ridl_rt::sample::Detection::InvalidValue(violation)
                                            }
                                            _ => ::ridl_rt::sample::Detection::Corrupt,
                                        },
                                    ),
                                ),
                            )
                        }
                    }
                }
            };
            Ok(::ridl_rt::sample::Sample {
                value,
                provenance,
                freshness: raw.freshness,
                envelope: raw.envelope,
            })
        }
        ///The number of instances of nested member `slots`.
        pub const SLOTS: ::core::primitive::usize = 5;
        /// The five indexed widgets.
        ///
        ///Returns a view of instance `index` of nested member `slots`, or `None` when `index` is `Self::SLOTS` or more. The view is the nested interface's client over this client's port, which it borrows for the length of each port call, and it reads, subscribes and calls under the instance's interface number. Several views may be open at the same time. A view takes no event: an event of the instance, once the view subscribed it, arrives on this client's `next_event` as `Event::Slots`.
        pub fn slots(
            &self,
            index: ::core::primitive::usize,
        ) -> ::core::option::Option<
            super::widget::Client<::ridl_rt::port::Borrowed<'_, P>>,
        > {
            const ROWS: [::core::primitive::usize; 5] = [1, 2, 3, 4, 5];
            if index >= Self::SLOTS {
                return ::core::option::Option::None;
            }
            let number = <super::Screen as ::ridl_rt::contract::Interface>::NESTED[ROWS[index]]
                .number;
            ::core::option::Option::Some(
                super::widget::Client::__ridl_view(
                    ::ridl_rt::port::Borrowed::new(&self.port),
                    number,
                ),
            )
        }
        /// The named widget.
        ///
        ///Returns a view of nested member `slot0`. The view is the nested interface's client over this client's port, which it borrows for the length of each port call, and it reads, subscribes and calls under the instance's interface number. Several views may be open at the same time. A view takes no event: an event of the instance, once the view subscribed it, arrives on this client's `next_event` as `Event::Slot0`.
        pub fn slot0(&self) -> super::widget::Client<::ridl_rt::port::Borrowed<'_, P>> {
            let number = <super::Screen as ::ridl_rt::contract::Interface>::NESTED[0]
                .number;
            super::widget::Client::__ridl_view(
                ::ridl_rt::port::Borrowed::new(&self.port),
                number,
            )
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > Client<P> {
        #[allow(dead_code)]
        pub(crate) fn __ridl_view(
            port: P,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) -> Self {
            Client {
                port: ::core::cell::RefCell::new(port),
                iface,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Bind for Client<P>
    where
        super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        type Port = P;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Screen as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Screen` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: P) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            <super::Screen as __ridl_face::__RidlFace<
                P::Encoding,
            >>::register_checks(
                &port,
                <super::Screen as ::ridl_rt::contract::Interface>::NUMBER,
            );
            <super::Widget as super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >>::register_checks(
                &port,
                <super::Screen as ::ridl_rt::contract::Interface>::NESTED[1].number,
            );
            <super::Widget as super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >>::register_checks(
                &port,
                <super::Screen as ::ridl_rt::contract::Interface>::NESTED[2].number,
            );
            <super::Widget as super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >>::register_checks(
                &port,
                <super::Screen as ::ridl_rt::contract::Interface>::NESTED[3].number,
            );
            <super::Widget as super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >>::register_checks(
                &port,
                <super::Screen as ::ridl_rt::contract::Interface>::NESTED[4].number,
            );
            <super::Widget as super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >>::register_checks(
                &port,
                <super::Screen as ::ridl_rt::contract::Interface>::NESTED[5].number,
            );
            <super::Widget as super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >>::register_checks(
                &port,
                <super::Screen as ::ridl_rt::contract::Interface>::NESTED[0].number,
            );
            Client {
                port: ::core::cell::RefCell::new(port),
                iface: <super::Screen as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        type Interface = super::Screen;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {}
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Events for Client<P>
    where
        super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        type Next<'a> = NextEvent<'a, P> where Self: 'a;
        /// Takes the next occurrence of any subscribed event of interface `Screen`, routed to its variant by ordinal, as a future: it resolves when an occurrence is waiting and is `Pending` while none is. One method serves every event, because the payload type is not known until the occurrence's ordinal is read. The future holds this client's port until it is dropped.
        ///
        /// The interface number is checked before the ordinal, for the reason `serve` checks it: a port is attached to a whole catalog, ordinals restart at 1 in each interface, and an occurrence of a sibling interface at the same ordinal would otherwise be decoded as this interface's payload. Such an occurrence is reported as `Contract::UnknownInteraction`; `EventSource::next` has already consumed it, so this face cannot hand it back to the interface it belongs to. Subscribe on a port this interface owns.
        ///
        /// An occurrence of an instance of a nested member, which a view of the instance subscribed, is taken here too, and is routed by its interface number to the member's variant, with the instance's index for an indexed member. A view takes no event.
        fn next_event(&mut self) -> NextEvent<'_, P> {
            NextEvent {
                port: self.port.get_mut(),
                iface: self.iface,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > Subscribe for Client<P>
    where
        super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        /// The screen dimmed to a level.
        ///
        ///Starts delivery of event `dimmed`.
        ///
        /// # Rules
        ///
        /// - interval 100000 ..= 1000000 us
        fn subscribe_dimmed(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::SubscribeError> {
            self.port
                .get_mut()
                .subscribe(self.iface, &[::ridl_rt::contract::Ordinal(2u32)])
        }
    }
    ///One occurrence of an event of interface `Screen`.
    #[derive(Debug, Clone, PartialEq)]
    pub enum Event {
        ///An occurrence of event `dimmed`.
        Dimmed(::ridl_rt::sample::Occurrence<super::Level>),
        ///An occurrence of an event of an instance of nested member `slots`, after the instance's index.
        Slots(::core::primitive::usize, super::widget::Event),
        ///An occurrence of an event of nested member `slot0`.
        Slot0(super::widget::Event),
    }
    ///The future of `ridl_rt::face::Events::next_event` on the `Client` of interface `Screen`. Each poll registers its interest in the interface's events, reads the queue once, and returns: an occurrence resolves it, and a read failure resolves it with that failure. It can be polled again after it resolved, for the next occurrence.
    #[must_use = "an occurrence is taken only when the future is polled"]
    pub struct NextEvent<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for NextEvent<'_, P>
    where
        super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        type Output = ::core::result::Result<Event, ::ridl_rt::port::ReadError>;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            this.port.wake_on(::ridl_rt::port::Interest::Event(this.iface), cx.waker());
            this.port
                .wake_on(
                    ::ridl_rt::port::Interest::Event(
                        <super::Screen as ::ridl_rt::contract::Interface>::NESTED[1]
                            .number,
                    ),
                    cx.waker(),
                );
            this.port
                .wake_on(
                    ::ridl_rt::port::Interest::Event(
                        <super::Screen as ::ridl_rt::contract::Interface>::NESTED[2]
                            .number,
                    ),
                    cx.waker(),
                );
            this.port
                .wake_on(
                    ::ridl_rt::port::Interest::Event(
                        <super::Screen as ::ridl_rt::contract::Interface>::NESTED[3]
                            .number,
                    ),
                    cx.waker(),
                );
            this.port
                .wake_on(
                    ::ridl_rt::port::Interest::Event(
                        <super::Screen as ::ridl_rt::contract::Interface>::NESTED[4]
                            .number,
                    ),
                    cx.waker(),
                );
            this.port
                .wake_on(
                    ::ridl_rt::port::Interest::Event(
                        <super::Screen as ::ridl_rt::contract::Interface>::NESTED[5]
                            .number,
                    ),
                    cx.waker(),
                );
            this.port
                .wake_on(
                    ::ridl_rt::port::Interest::Event(
                        <super::Screen as ::ridl_rt::contract::Interface>::NESTED[0]
                            .number,
                    ),
                    cx.waker(),
                );
            match poll_next_event(&mut *this.port, this.iface) {
                Ok(Some(event)) => ::core::task::Poll::Ready(Ok(event)),
                Ok(None) => ::core::task::Poll::Pending,
                Err(error) => ::core::task::Poll::Ready(Err(error)),
            }
        }
    }
    pub(crate) fn poll_next_event<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource,
    >(
        port: &mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
    ) -> ::core::result::Result<
        ::core::option::Option<Event>,
        ::ridl_rt::port::ReadError,
    >
    where
        super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        let mut __buf = <super::Screen as ::ridl_rt::contract::Sizes<
            P::Encoding,
        >>::EVENT_BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let Some(occurrence) = port.next(buf)? else {
            return Ok(None);
        };
        if occurrence.iface == iface {
            return <super::Screen as __ridl_face::__RidlFace<
                P::Encoding,
            >>::decode_event(&occurrence, &buf[..occurrence.len])
                .map(Some);
        }
        for (index, row) in [1, 2, 3, 4, 5].into_iter().enumerate() {
            if occurrence.iface
                == <super::Screen as ::ridl_rt::contract::Interface>::NESTED[row].number
            {
                return <super::Widget as super::widget::__ridl_face::__RidlFace<
                    P::Encoding,
                >>::decode_event(&occurrence, &buf[..occurrence.len])
                    .map(|event| Some(Event::Slots(index, event)));
            }
        }
        if occurrence.iface
            == <super::Screen as ::ridl_rt::contract::Interface>::NESTED[0].number
        {
            return <super::Widget as super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >>::decode_event(&occurrence, &buf[..occurrence.len])
                .map(|event| Some(Event::Slot0(event)));
        }
        Err(
            ::ridl_rt::port::ReadError::Contract(
                ::ridl_rt::error::Contract::UnknownInteraction,
            ),
        )
    }
    ///Stages the invalid state of one signal of interface `Screen`: one method per signal, implemented by `Publisher`. A trait rather than inherent methods so that a member of the interface may be named `invalidate<Signal>`; `prelude` brings it into scope anonymously.
    pub trait Invalidate {
        ///Stages the invalid state for signal `brightness`, with `Cause::Declared`. It is published by `commit`.
        fn invalidate_brightness(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError>;
    }
    ///The provider face of interface `Screen`'s signals and events. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `commit` is `ridl_rt::face::Publish`'s and `invalidate_<signal>` is this module's `Invalidate`'s, all in scope through `prelude`.
    pub struct Publisher<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > {
        port: ::core::cell::RefCell<W>,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > Publisher<W>
    where
        super::Screen: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        /// The screen's brightness.
        ///
        ///Stages a new value for signal `brightness`. It is published by `commit`.
        ///
        /// # Rules
        ///
        /// - period 10000 us
        pub fn brightness(
            &mut self,
            value: super::Level,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError> {
            let mut __buf = <super::Level as ::ridl_rt::payload::Payload<
                W::Encoding,
            >>::BUFFER;
            let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
                &mut __buf,
            );
            let bytes = match ::ridl_rt::payload::Ref::<
                super::Level,
                W::Encoding,
            >::encode(&value, buf) {
                Ok(encoded) => encoded.bytes(),
                Err(::ridl_rt::payload::EncodeError::Contract(__violation)) => {
                    return ::core::result::Result::Err(
                        ::ridl_rt::port::WriteError::Contract(
                            ::ridl_rt::error::Contract::InvalidValue(__violation),
                        ),
                    );
                }
                Err(::ridl_rt::payload::EncodeError::Capacity { needed, available }) => {
                    unreachable!(
                        "encoding `Level` needs {} bytes and the payload buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                        needed, available
                    )
                }
                Err(_) => unreachable!("encoding `Level` failed"),
            };
            self.port
                .get_mut()
                .set(self.iface, ::ridl_rt::contract::Ordinal(1u32), bytes)
        }
        /// The screen dimmed to a level.
        ///
        ///Raises one occurrence of event `dimmed`.
        ///
        /// # Rules
        ///
        /// - interval 100000 ..= 1000000 us
        pub fn dimmed(
            &mut self,
            value: super::Level,
        ) -> ::core::result::Result<(), ::ridl_rt::port::RaiseError> {
            let mut __buf = <super::Level as ::ridl_rt::payload::Payload<
                W::Encoding,
            >>::BUFFER;
            let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
                &mut __buf,
            );
            let bytes = match ::ridl_rt::payload::Ref::<
                super::Level,
                W::Encoding,
            >::encode(&value, buf) {
                Ok(encoded) => encoded.bytes(),
                Err(::ridl_rt::payload::EncodeError::Contract(__violation)) => {
                    return ::core::result::Result::Err(
                        ::ridl_rt::port::RaiseError::Contract(
                            ::ridl_rt::error::Contract::InvalidValue(__violation),
                        ),
                    );
                }
                Err(::ridl_rt::payload::EncodeError::Capacity { needed, available }) => {
                    unreachable!(
                        "encoding `Level` needs {} bytes and the payload buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                        needed, available
                    )
                }
                Err(_) => unreachable!("encoding `Level` failed"),
            };
            self.port
                .get_mut()
                .raise(
                    self.iface,
                    ::ridl_rt::contract::Ordinal(2u32),
                    bytes,
                    ::core::option::Option::None,
                )
        }
        ///The number of instances of nested member `slots`.
        pub const SLOTS: ::core::primitive::usize = 5;
        /// The five indexed widgets.
        ///
        ///Returns a view of instance `index` of nested member `slots`, or `None` when `index` is `Self::SLOTS` or more. The view is the nested interface's publisher over this publisher's port, which it borrows for the length of each port call, and it stages signals and raises events under the instance's interface number. Several views may be open at the same time. A commit through a view publishes the values staged under that instance on a port that has a commit of its own for each interface (`SignalWriter::commit_interface`); a port that keeps the default of that method commits every staged value. The commit of this publisher commits every value staged through it and through each of its views.
        pub fn slots(
            &self,
            index: ::core::primitive::usize,
        ) -> ::core::option::Option<
            super::widget::Publisher<::ridl_rt::port::Borrowed<'_, W>>,
        > {
            const ROWS: [::core::primitive::usize; 5] = [1, 2, 3, 4, 5];
            if index >= Self::SLOTS {
                return ::core::option::Option::None;
            }
            let number = <super::Screen as ::ridl_rt::contract::Interface>::NESTED[ROWS[index]]
                .number;
            ::core::option::Option::Some(
                super::widget::Publisher::__ridl_view(
                    ::ridl_rt::port::Borrowed::new(&self.port),
                    number,
                ),
            )
        }
        /// The named widget.
        ///
        ///Returns a view of nested member `slot0`. The view is the nested interface's publisher over this publisher's port, which it borrows for the length of each port call, and it stages signals and raises events under the instance's interface number. Several views may be open at the same time. A commit through a view publishes the values staged under that instance on a port that has a commit of its own for each interface (`SignalWriter::commit_interface`); a port that keeps the default of that method commits every staged value. The commit of this publisher commits every value staged through it and through each of its views.
        pub fn slot0(
            &self,
        ) -> super::widget::Publisher<::ridl_rt::port::Borrowed<'_, W>> {
            let number = <super::Screen as ::ridl_rt::contract::Interface>::NESTED[0]
                .number;
            super::widget::Publisher::__ridl_view(
                ::ridl_rt::port::Borrowed::new(&self.port),
                number,
            )
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > Publisher<W> {
        #[allow(dead_code)]
        pub(crate) fn __ridl_view(
            port: W,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) -> Self {
            Publisher {
                port: ::core::cell::RefCell::new(port),
                iface,
            }
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > ::ridl_rt::face::Bind for Publisher<W>
    where
        super::Screen: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        type Port = W;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Screen as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Screen` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: W) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            Publisher {
                port: ::core::cell::RefCell::new(port),
                iface: <super::Screen as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > ::ridl_rt::face::Face for Publisher<W>
    where
        super::Screen: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        type Interface = super::Screen;
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > ::ridl_rt::face::ProviderFace for Publisher<W>
    where
        super::Screen: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {}
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > ::ridl_rt::face::Publish for Publisher<W>
    where
        super::Screen: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        /// Publishes the staged signal changes: every change staged
        /// through this publisher and through each of its views when
        /// this is the publisher of its interface, and only the
        /// changes staged under this instance's interface number
        /// when this is the view of one instance.
        fn commit(&mut self) {
            if self.iface == <super::Screen as ::ridl_rt::contract::Interface>::NUMBER {
                self.port.get_mut().commit()
            } else {
                self.port.get_mut().commit_interface(self.iface)
            }
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > Invalidate for Publisher<W>
    where
        super::Screen: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        fn invalidate_brightness(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError> {
            self.port
                .get_mut()
                .invalidate(self.iface, ::ridl_rt::contract::Ordinal(1u32))
        }
    }
    /// What an application implements to serve interface `Screen`'s calls.
    ///
    /// The calls of an instance of a nested member are served by the provider the member's accessor returns, which implements the nested interface's own `Provider`.
    pub trait Provider {
        ///The provider of the instances of nested member `slots`.
        type Slots: super::widget::Provider;
        /// The five indexed widgets.
        ///
        ///Returns the provider of instance `index` of nested member `slots`, which serves the commands and queries of that instance. `serve` calls it only with an `index` below 5, the member's count.
        fn slots(&mut self, index: ::core::primitive::usize) -> &mut Self::Slots;
        ///The provider of the instances of nested member `slot0`.
        type Slot0: super::widget::Provider;
        /// The named widget.
        ///
        ///Returns the provider of nested member `slot0`, which serves the commands and queries of that instance.
        fn slot0(&mut self) -> &mut Self::Slot0;
    }
    pub(crate) fn dispatch<H, P>(
        h: &mut H,
        p: &mut P,
        buf: &mut [u8],
        budget: &mut usize,
    ) -> ::core::result::Result<usize, ::ridl_rt::port::ReadError>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler,
        P: Provider,
        super::Screen: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        if buf.len()
            < <super::Screen as ::ridl_rt::contract::Sizes<H::Encoding>>::MAX_BUFFER_SIZE
        {
            return Ok(0);
        }
        let mut settled = 0usize;
        while *budget > 0 {
            let settlement = match h.next_claim(buf) {
                Ok(None) => break,
                Err(::ridl_rt::port::ReadError::ShortClaim { claim, .. }) => {
                    let settlement = h
                        .settle(
                            claim,
                            Err(
                                ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Corrupt,
                                ),
                            ),
                        );
                    if settlement.is_err() {
                        return Ok(settled);
                    }
                    settlement
                }
                Err(error) => return Err(error),
                Ok(Some(claim)) => {
                    if let ::core::option::Option::Some(index) = [1, 2, 3, 4, 5]
                        .iter()
                        .position(|&row| {
                            <super::Screen as ::ridl_rt::contract::Interface>::NESTED[row]
                                .number == claim.iface
                        })
                    {
                        <super::Widget as super::widget::__ridl_face::__RidlFace<
                            H::Encoding,
                        >>::dispatch_claim(
                            h,
                            <P as Provider>::slots(p, index),
                            &claim,
                            buf,
                        )
                    } else if claim.iface
                        == <super::Screen as ::ridl_rt::contract::Interface>::NESTED[0]
                            .number
                    {
                        <super::Widget as super::widget::__ridl_face::__RidlFace<
                            H::Encoding,
                        >>::dispatch_claim(h, <P as Provider>::slot0(p), &claim, buf)
                    } else {
                        h.settle(
                            claim.id,
                            Err(
                                ::ridl_rt::error::CallError::Contract(
                                    ::ridl_rt::error::Contract::UnknownInteraction,
                                ),
                            ),
                        )
                    }
                }
            };
            *budget -= 1;
            if settlement.is_ok() {
                settled += 1;
            }
        }
        Ok(settled)
    }
    const SERVE_BUDGET: usize = 32;
    /// Serves interface `Screen`'s commands and queries with `p`, over the handler port `h`, and returns the future that does the serving. `Handler::serve` is called with the interface's command and query ordinals when this function runs; a refusal is a future that is ready with `ProviderError::Serve`. Each poll of the future registers its interest in the interface's claims, then takes and settles the claims the handler has, at most 32 in one poll, so that one poll does not hold a single-threaded executor while callers keep sending. A poll that took 32 claims wakes the future's waker and is `Pending`, so the executor polls it again after other tasks have run; a poll that found no claim left before 32 is `Pending` without waking it. Under `ridl_rt::task::noop_waker` that wake is discarded, so a frame loop that polls the future once per frame settles at most 32 claims per frame; a frame loop that polls with `ridl_rt::task::flag_waker` polls again while its flag was set, up to the loop's own limit of polls per frame. The future resolves only when the handler port fails, to `ProviderError::Claim`; every claim settled before the failure stays settled. `h` is held by value and `p` by `&mut` until the future is dropped.
    ///
    /// # Panics
    ///
    /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before `Handler::serve` is called. A program that must not panic makes the same comparison first, `h.catalog() == <Screen as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Screen` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
    ///
    /// # Nested members
    ///
    /// `Handler::serve` is also called under the number of each instance of nested member `slots`, `slot0`, with the nested interface's command and query ordinals, and each poll registers its interest in the claims of each of those numbers. A claim under an instance's number is served by the provider that the member's accessor on `Provider` returns for that instance, as the nested interface's own `serve` would serve it. A refusal of any of those calls is a future that is ready with `ProviderError::Serve`: the calls stop at the first refusal, and the numbers served before it stay registered with the handler, because `Handler` has no call that withdraws a number. The interface has no call of its own, so its own number is not served.
    #[track_caller]
    pub fn serve<H, P>(mut h: H, p: &mut P) -> Serve<'_, H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
        super::Screen: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        check_catalog(::ridl_rt::port::Attached::catalog(&h));
        let state = match h
            .serve(
                <super::Screen as ::ridl_rt::contract::Interface>::NESTED[1].number,
                &[::ridl_rt::contract::Ordinal(3u32), ::ridl_rt::contract::Ordinal(4u32)],
            )
            .and_then(|()| {
                h
                    .serve(
                        <super::Screen as ::ridl_rt::contract::Interface>::NESTED[2]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Screen as ::ridl_rt::contract::Interface>::NESTED[3]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Screen as ::ridl_rt::contract::Interface>::NESTED[4]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Screen as ::ridl_rt::contract::Interface>::NESTED[5]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Screen as ::ridl_rt::contract::Interface>::NESTED[0]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                        ],
                    )
            })
        {
            Ok(()) => ServeState::Serving,
            Err(error) => ServeState::Refused(error),
        };
        Serve {
            handler: h,
            provider: p,
            buf: <super::Screen as ::ridl_rt::contract::Sizes<
                H::Encoding,
            >>::CLAIM_BUFFER,
            state,
        }
    }
    ///The future `serve` returns over interface `Screen`. It holds the handler, the provider, and the claim buffer of `<Screen as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the encoding the handler port carries. It never resolves to `Ok`, and polling it again after it resolved panics.
    #[must_use = "claims are served only while the future is polled"]
    pub struct Serve<
        'a,
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    >
    where
        super::Screen: ::ridl_rt::contract::Sizes<H::Encoding>,
    {
        handler: H,
        provider: &'a mut P,
        buf: <super::Screen as ::ridl_rt::contract::Sizes<H::Encoding>>::ClaimBuffer,
        state: ServeState,
    }
    #[derive(Clone, Copy)]
    enum ServeState {
        Refused(::ridl_rt::port::ServeError),
        Serving,
        Done,
    }
    /// `Unpin` whatever `H` is: nothing in the future is pinned, and a
    /// frame loop that stores it in its own state polls it through
    /// `Pin::new`.
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    > ::core::marker::Unpin for Serve<'_, H, P>
    where
        super::Screen: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {}
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    > ::core::future::Future for Serve<'_, H, P>
    where
        super::Screen: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        type Output = ::core::result::Result<
            ::core::convert::Infallible,
            ::ridl_rt::error::ProviderError,
        >;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            match this.state {
                ServeState::Done => panic!("`Serve` polled after completion"),
                ServeState::Refused(error) => {
                    this.state = ServeState::Done;
                    ::core::task::Poll::Ready(
                        Err(::ridl_rt::error::ProviderError::Serve(error)),
                    )
                }
                ServeState::Serving => {
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Screen as ::ridl_rt::contract::Interface>::NESTED[1]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Screen as ::ridl_rt::contract::Interface>::NESTED[2]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Screen as ::ridl_rt::contract::Interface>::NESTED[3]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Screen as ::ridl_rt::contract::Interface>::NESTED[4]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Screen as ::ridl_rt::contract::Interface>::NESTED[5]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Screen as ::ridl_rt::contract::Interface>::NESTED[0]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    let mut budget = SERVE_BUDGET;
                    match dispatch(
                        &mut this.handler,
                        &mut *this.provider,
                        ::core::convert::AsMut::as_mut(&mut this.buf),
                        &mut budget,
                    ) {
                        Ok(_) => {
                            if budget == 0 {
                                cx.waker().wake_by_ref();
                            }
                            ::core::task::Poll::Pending
                        }
                        Err(error) => {
                            this.state = ServeState::Done;
                            ::core::task::Poll::Ready(
                                Err(::ridl_rt::error::ProviderError::Claim(error)),
                            )
                        }
                    }
                }
            }
        }
    }
    pub(crate) mod __ridl_face {
        pub trait __RidlFace<E: ::ridl_rt::encoding::Encoding> {
            fn register_checks<P: ::ridl_rt::port::SignalReader>(
                port: &P,
                iface: ::ridl_rt::contract::InterfaceNo,
            );
            fn decode_event(
                occurrence: &::ridl_rt::port::RawOccurrence,
                bytes: &[u8],
            ) -> ::core::result::Result<super::Event, ::ridl_rt::port::ReadError>;
        }
    }
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Screen
    where
        super::Screen: ::ridl_rt::contract::Sizes<E>,
        super::Level: ::ridl_rt::payload::Payload<E>,
    {
        fn register_checks<P: ::ridl_rt::port::SignalReader>(
            port: &P,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) {
            ::ridl_rt::port::SignalReader::check_with(
                port,
                iface,
                ::ridl_rt::contract::Ordinal(1u32),
                ::ridl_rt::payload::check::<super::Level, E>,
            );
        }
        fn decode_event(
            occurrence: &::ridl_rt::port::RawOccurrence,
            bytes: &[u8],
        ) -> ::core::result::Result<Event, ::ridl_rt::port::ReadError> {
            match occurrence.ord {
                ::ridl_rt::contract::Ordinal(2u32) => {
                    Ok(
                        Event::Dimmed(::ridl_rt::sample::Occurrence {
                            payload: match ::ridl_rt::payload::Ref::<
                                super::Level,
                                E,
                            >::verify(bytes) {
                                Ok(checked) => Ok(checked.decode()),
                                Err(
                                    ::ridl_rt::payload::VerifyError::Contract(violation),
                                ) => {
                                    Err(::ridl_rt::sample::Detection::InvalidValue(violation))
                                }
                                Err(_) => Err(::ridl_rt::sample::Detection::Corrupt),
                            },
                            envelope: occurrence.envelope,
                        }),
                    )
                }
                _ => {
                    Err(
                        ::ridl_rt::port::ReadError::Contract(
                            ::ridl_rt::error::Contract::UnknownInteraction,
                        ),
                    )
                }
            }
        }
    }
    ///The traits a consumer of interface `Screen`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `next_event`, `subscribe_<event>`, `commit`, `invalidate_<signal>`, `with_timeout`, `set_timeout` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
        pub use ::ridl_rt::face::Events;
        pub use super::Subscribe as _;
        pub use ::ridl_rt::face::Publish;
        pub use super::Invalidate as _;
        #[cfg(feature = "std")]
        pub use ::ridl_rt::face::Timeout;
    }
    ///The blocking face of interface `Screen`, under the crate's `std` feature: `Client`, and `serve` when the interface declares a command or a query, as `ridl_rt::task::block_on` over the async face's futures, each bounded by a timeout. What a call does is the future's; this module adds the thread's wait and the timeout.
    #[cfg(feature = "std")]
    pub mod blocking {
        fn __deadline_after(
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::option::Option<::std::time::Instant> {
            timeout.and_then(|timeout| ::std::time::Instant::now().checked_add(timeout))
        }
        ///The blocking consumer face of interface `Screen`: the async `Client` with a timeout, over the same ports. Every call is `ridl_rt::task::block_on` over the async call's future, so a call parks the calling thread until its outcome or this client's timeout. The port measures the bound of a sent call and ends the call with the expired outcome when it decides that the call is lost; a runtime that also wakes the waiter then ends a blocking call with no client timeout. `ridl-loopback` expires a call only when it is read and wakes nobody when its clock is advanced, so over it a call that no provider serves returns only at this client's timeout. The timeout is `None` until `with_timeout` or `set_timeout` sets it, and with none a call returns only with its outcome, or with the expired outcome of a port that decides the call is lost and wakes the waiter. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `with_timeout` and `set_timeout` are `ridl_rt::face::Timeout`'s, `next_event` is `ridl_rt::face::Events`'s and `subscribe_<event>` is the parent module's `Subscribe`'s, all in scope through the parent module's `prelude`.
        pub struct Client<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > {
            inner: super::Client<P>,
            timeout: ::core::option::Option<::std::time::Duration>,
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > Client<P>
        where
            super::super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            /// The screen's brightness.
            ///
            ///Reads signal `brightness`, as `Client::brightness` does: a read never waits.
            ///
            /// # Rules
            ///
            /// - period 10000 us
            pub fn brightness(
                &self,
            ) -> ::core::result::Result<
                ::ridl_rt::sample::Sample<super::super::Level>,
                ::ridl_rt::port::ReadError,
            > {
                super::Client::brightness(&self.inner)
            }
            /// The five indexed widgets.
            ///
            ///Returns a view of instance `index` of nested member `slots`, as `super::Client::slots` does, or `None` when `index` is `super::Client::SLOTS` or more. The view is the nested interface's blocking client, with this client's timeout.
            pub fn slots(
                &self,
                index: ::core::primitive::usize,
            ) -> ::core::option::Option<
                super::super::widget::blocking::Client<::ridl_rt::port::Borrowed<'_, P>>,
            > {
                super::Client::slots(&self.inner, index)
                    .map(|view| super::super::widget::blocking::Client::__ridl_view(
                        view,
                        self.timeout,
                    ))
            }
            /// The named widget.
            ///
            ///Returns a view of nested member `slot0`, as `super::Client::slot0` does. The view is the nested interface's blocking client, with this client's timeout.
            pub fn slot0(
                &self,
            ) -> super::super::widget::blocking::Client<
                ::ridl_rt::port::Borrowed<'_, P>,
            > {
                super::super::widget::blocking::Client::__ridl_view(
                    super::Client::slot0(&self.inner),
                    self.timeout,
                )
            }
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > Client<P> {
            #[allow(dead_code)]
            pub(crate) fn __ridl_view(
                inner: super::Client<P>,
                timeout: ::core::option::Option<::std::time::Duration>,
            ) -> Self {
                Client { inner, timeout }
            }
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Bind for Client<P>
        where
            super::super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            type Port = P;
            /// Binds the face to a port, with no timeout. The port is held by value: pass a handle, or a `&mut` borrow of one.
            ///
            /// # Panics
            ///
            /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::Client`'s `new`. A program that must not panic makes the same comparison first, `port.catalog() == <Screen as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Screen` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
            #[track_caller]
            fn new(port: P) -> Self {
                Client {
                    inner: <super::Client<P> as ::ridl_rt::face::Bind>::new(port),
                    timeout: None,
                }
            }
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Face for Client<P>
        where
            super::super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            type Interface = super::super::Screen;
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::ConsumerFace for Client<P>
        where
            super::super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {}
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Timeout for Client<P>
        where
            super::super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            /// Sets the timeout every waiting method of this client is
            /// bounded by, and returns the client. A timeout shorter than a
            /// member's `max` is accepted, and ends the call first; a longer
            /// one ends an unserved call at `max` only on a runtime that
            /// expires the call at its deadline and wakes it.
            fn with_timeout(mut self, timeout: ::std::time::Duration) -> Self {
                self.timeout = Some(timeout);
                self
            }
            /// Sets or clears the timeout every waiting method of this
            /// client is bounded by.
            fn set_timeout(
                &mut self,
                timeout: ::core::option::Option<::std::time::Duration>,
            ) {
                self.timeout = timeout;
            }
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Events for Client<P>
        where
            super::super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            type Next<'a> = ::core::result::Result<
                ::core::option::Option<super::Event>,
                ::ridl_rt::port::ReadError,
            >
            where
                Self: 'a;
            ///Waits for the next occurrence of any subscribed event of interface `Screen` and returns it, routed to its variant by ordinal, or `Ok(None)` when this client's timeout passes first. With no timeout it returns only with an occurrence or a read failure. It is `block_on` over the async client's `ridl_rt::face::Events::next_event`.
            fn next_event(
                &mut self,
            ) -> ::core::result::Result<
                ::core::option::Option<super::Event>,
                ::ridl_rt::port::ReadError,
            > {
                let __deadline = __deadline_after(self.timeout);
                let mut __next = ::ridl_rt::face::Events::next_event(&mut self.inner);
                match ::ridl_rt::task::block_on(&mut __next, __deadline) {
                    Some(Ok(event)) => Ok(Some(event)),
                    Some(Err(error)) => Err(error),
                    None => Ok(None),
                }
            }
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > super::Subscribe for Client<P>
        where
            super::super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            /// The screen dimmed to a level.
            ///
            ///Starts delivery of event `dimmed`, as the async client's `Subscribe::subscribe_dimmed` does.
            ///
            /// # Rules
            ///
            /// - interval 100000 ..= 1000000 us
            fn subscribe_dimmed(
                &mut self,
            ) -> ::core::result::Result<(), ::ridl_rt::port::SubscribeError> {
                super::Subscribe::subscribe_dimmed(&mut self.inner)
            }
        }
        /// Serves interface `Screen`'s commands and queries with `p`, over the handler port `h`, on the calling thread, until the handler port fails or `timeout` passes: it is `block_on` over `serve`. A failure is returned as `serve`'s future resolves to it; the timeout is `Ok(())`, so a loop that also does other work can call this repeatedly. With `None` it returns only on a failure. `h` is dropped when this returns.
        ///
        /// # Panics
        ///
        /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::serve`. A program that must not panic makes the same comparison first, `h.catalog() == <Screen as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Screen` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        pub fn serve<H, P>(
            h: H,
            p: &mut P,
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::result::Result<(), ::ridl_rt::error::ProviderError>
        where
            H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
                + ::ridl_rt::port::Wakeable,
            P: super::Provider,
            super::super::Screen: ::ridl_rt::contract::Sizes<H::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                H::Encoding,
            >,
        {
            let __deadline = __deadline_after(timeout);
            let mut __serve = super::serve(h, p);
            match ::ridl_rt::task::block_on(&mut __serve, __deadline) {
                Some(Ok(never)) => match never {}
                Some(Err(error)) => Err(error),
                None => Ok(()),
            }
        }
    }
}
/// A panel with calls of its own next to one named widget.
///
///The generated interaction face of interface `Panel`.
#[allow(clippy::module_inception)]
pub mod panel {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct DimCorrelation(pub ::ridl_rt::port::Correlation);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct GlowCorrelation(pub ::ridl_rt::port::Correlation);
    #[track_caller]
    fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
        let expected = <super::Panel as ::ridl_rt::contract::Interface>::CATALOG;
        if *found != *expected {
            ::core::panic!(
                "the face of interface `Panel` was generated from catalog {:?}, but the port is attached to catalog {:?}",
                expected, found
            );
        }
    }
    ///The consumer face of interface `Panel`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s and `next_event` is `ridl_rt::face::Events`'s, both in scope through `prelude`.
    pub struct Client<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > {
        port: ::core::cell::RefCell<P>,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > Client<P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        /// Dims the panel to a level.
        ///
        /// Sends command `dim` and returns its future. The call is sent when this method runs, not when the future is first polled, and the future resolves on the outcome. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 50000 us
        ///
        /// # Parameters
        ///
        /// - `level`
        ///   - range 0 ..= 100
        pub fn dim(&mut self, level: super::Level) -> DimCall<'_, P> {
            let __arg = level;
            let deadline = <super::PanelDim as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.get_mut().now().0.saturating_add(max.0),
                ));
            let phase = match send_dim(self.port.get_mut(), self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            self.port.get_mut(),
                            correlation.0,
                            deadline,
                        );
                    }
                    DimPhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => DimPhase::Unsent(__arg),
                Err(error) => DimPhase::Failed(error),
            };
            DimCall {
                port: self.port.get_mut(),
                iface: self.iface,
                phase,
                deadline,
            }
        }
        /// Reads the panel's level at `at`.
        ///
        /// Sends query `glow` and returns its future. The call is sent when this method runs, not when the future is first polled, and the future resolves on the outcome. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 200000 us
        ///
        /// # Parameters
        ///
        /// - `at`
        ///   - range 0 ..= 100
        pub fn glow(&mut self, at: super::Level) -> GlowCall<'_, P> {
            let __arg = at;
            let deadline = <super::PanelGlow as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.get_mut().now().0.saturating_add(max.0),
                ));
            let phase = match send_glow(self.port.get_mut(), self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            self.port.get_mut(),
                            correlation.0,
                            deadline,
                        );
                    }
                    GlowPhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => GlowPhase::Unsent(__arg),
                Err(error) => GlowPhase::Failed(error),
            };
            GlowCall {
                port: self.port.get_mut(),
                iface: self.iface,
                phase,
                deadline,
            }
        }
        /// The panel's widget.
        ///
        ///Returns a view of nested member `widget`. The view is the nested interface's client over this client's port, which it borrows for the length of each port call, and it reads, subscribes and calls under the instance's interface number. Several views may be open at the same time. A view takes no event: an event of the instance, once the view subscribed it, arrives on this client's `next_event` as `Event::Widget`.
        pub fn widget(&self) -> super::widget::Client<::ridl_rt::port::Borrowed<'_, P>> {
            let number = <super::Panel as ::ridl_rt::contract::Interface>::NESTED[0]
                .number;
            super::widget::Client::__ridl_view(
                ::ridl_rt::port::Borrowed::new(&self.port),
                number,
            )
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > Client<P> {
        #[allow(dead_code)]
        pub(crate) fn __ridl_view(
            port: P,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) -> Self {
            Client {
                port: ::core::cell::RefCell::new(port),
                iface,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Bind for Client<P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        type Port = P;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Panel as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Panel` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: P) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            <super::Widget as super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >>::register_checks(
                &port,
                <super::Panel as ::ridl_rt::contract::Interface>::NESTED[0].number,
            );
            Client {
                port: ::core::cell::RefCell::new(port),
                iface: <super::Panel as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        type Interface = super::Panel;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {}
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Events for Client<P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        type Next<'a> = NextEvent<'a, P> where Self: 'a;
        /// Takes the next occurrence of any subscribed event of interface `Panel`, routed to its variant by ordinal, as a future: it resolves when an occurrence is waiting and is `Pending` while none is. One method serves every event, because the payload type is not known until the occurrence's ordinal is read. The future holds this client's port until it is dropped.
        ///
        /// The interface number is checked before the ordinal, for the reason `serve` checks it: a port is attached to a whole catalog, ordinals restart at 1 in each interface, and an occurrence of a sibling interface at the same ordinal would otherwise be decoded as this interface's payload. Such an occurrence is reported as `Contract::UnknownInteraction`; `EventSource::next` has already consumed it, so this face cannot hand it back to the interface it belongs to. Subscribe on a port this interface owns.
        ///
        /// An occurrence of an instance of a nested member, which a view of the instance subscribed, is taken here too, and is routed by its interface number to the member's variant, with the instance's index for an indexed member. A view takes no event.
        fn next_event(&mut self) -> NextEvent<'_, P> {
            NextEvent {
                port: self.port.get_mut(),
                iface: self.iface,
            }
        }
    }
    ///One occurrence of an event of interface `Panel`.
    #[derive(Debug, Clone, PartialEq)]
    pub enum Event {
        ///An occurrence of an event of nested member `widget`.
        Widget(super::widget::Event),
    }
    ///The future of command `dim`, returned by `Client::dim`. It resolves to the delivery acknowledgment: `Ok(())`, or the outcome the provider settled; to `ClientError::Send` when the call was not sent, including `SendError::Busy` when no slot was free within the call's bound; and, once the call was sent, only to the outcome the port returns. The future hands the call's deadline to the port with `Caller::expire_at` when it sends, and the port decides when the call is lost and which expired outcome it then returns. Each poll registers its interest, reads the port once, and returns. Dropping the future while it waits for its outcome calls `Caller::forget` on the call; a future that has taken its outcome has already done so. Polling it again after it resolved panics.
    #[must_use = "the command was sent, or waits for a slot; its outcome is taken only when the future is polled"]
    pub struct DimCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: DimPhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum DimPhase {
        Unsent(super::Level),
        Waiting(DimCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > DimCall<'_, P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn expired(&self) -> bool {
            self.deadline.is_some_and(|deadline| self.port.now() > deadline)
        }
        #[cfg(feature = "std")]
        fn sent(&self) -> bool {
            matches!(self.phase, DimPhase::Waiting(_))
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for DimCall<'_, P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<(), ::ridl_rt::error::ClientError>;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, DimPhase::Done) {
                    DimPhase::Done => panic!("`DimCall` polled after completion"),
                    DimPhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    DimPhase::Unsent(__arg) => {
                        if this.expired() {
                            return ::core::task::Poll::Ready(
                                Err(
                                    ::ridl_rt::error::ClientError::Send(
                                        ::ridl_rt::port::SendError::Busy,
                                    ),
                                ),
                            );
                        }
                        this.port.wake_on(::ridl_rt::port::Interest::Slot, cx.waker());
                        match send_dim(&mut *this.port, this.iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = this.deadline {
                                    this.port.expire_at(correlation.0, deadline);
                                }
                                this.phase = DimPhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = DimPhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    DimPhase::Waiting(correlation) => {
                        this.port
                            .wake_on(
                                ::ridl_rt::port::Interest::Outcome(correlation.0),
                                cx.waker(),
                            );
                        let outcome = match poll_dim_ack(&mut *this.port, correlation) {
                            Some(outcome) => {
                                outcome.map_err(::ridl_rt::error::ClientError::Call)
                            }
                            None => {
                                this.phase = DimPhase::Waiting(correlation);
                                return ::core::task::Poll::Pending;
                            }
                        };
                        this.port.forget(correlation.0);
                        return ::core::task::Poll::Ready(outcome);
                    }
                }
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::ops::Drop for DimCall<'_, P> {
        fn drop(&mut self) {
            if let DimPhase::Waiting(correlation) = &self.phase {
                self.port.forget(correlation.0);
            }
        }
    }
    ///The future of query `glow`, returned by `Client::glow`. It resolves to the decoded reply, or the outcome the provider settled; to `ClientError::Send` when the call was not sent, including `SendError::Busy` when no slot was free within the call's bound; and, once the call was sent, only to the outcome the port returns. The future hands the call's deadline to the port with `Caller::expire_at` when it sends, and the port decides when the call is lost and which expired outcome it then returns. Each poll registers its interest, reads the port once, and returns. Dropping the future while it waits for its outcome calls `Caller::forget` on the call; a future that has taken its outcome has already done so. Polling it again after it resolved panics.
    #[must_use = "the query was sent, or waits for a slot; its outcome is taken only when the future is polled"]
    pub struct GlowCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: GlowPhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum GlowPhase {
        Unsent(super::Level),
        Waiting(GlowCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > GlowCall<'_, P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn expired(&self) -> bool {
            self.deadline.is_some_and(|deadline| self.port.now() > deadline)
        }
        #[cfg(feature = "std")]
        fn sent(&self) -> bool {
            matches!(self.phase, GlowPhase::Waiting(_))
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for GlowCall<'_, P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<
            super::Level,
            ::ridl_rt::error::ClientError,
        >;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, GlowPhase::Done) {
                    GlowPhase::Done => panic!("`GlowCall` polled after completion"),
                    GlowPhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    GlowPhase::Unsent(__arg) => {
                        if this.expired() {
                            return ::core::task::Poll::Ready(
                                Err(
                                    ::ridl_rt::error::ClientError::Send(
                                        ::ridl_rt::port::SendError::Busy,
                                    ),
                                ),
                            );
                        }
                        this.port.wake_on(::ridl_rt::port::Interest::Slot, cx.waker());
                        match send_glow(&mut *this.port, this.iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = this.deadline {
                                    this.port.expire_at(correlation.0, deadline);
                                }
                                this.phase = GlowPhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = GlowPhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    GlowPhase::Waiting(correlation) => {
                        this.port
                            .wake_on(
                                ::ridl_rt::port::Interest::Outcome(correlation.0),
                                cx.waker(),
                            );
                        let outcome = match poll_glow_reply(
                            &mut *this.port,
                            correlation,
                        ) {
                            Ok(Some(outcome)) => {
                                outcome.map_err(::ridl_rt::error::ClientError::Call)
                            }
                            Err(error) => Err(::ridl_rt::error::ClientError::Read(error)),
                            Ok(None) => {
                                this.phase = GlowPhase::Waiting(correlation);
                                return ::core::task::Poll::Pending;
                            }
                        };
                        this.port.forget(correlation.0);
                        return ::core::task::Poll::Ready(outcome);
                    }
                }
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::ops::Drop for GlowCall<'_, P> {
        fn drop(&mut self) {
            if let GlowPhase::Waiting(correlation) = &self.phase {
                self.port.forget(correlation.0);
            }
        }
    }
    ///The future of `ridl_rt::face::Events::next_event` on the `Client` of interface `Panel`. Each poll registers its interest in the interface's events, reads the queue once, and returns: an occurrence resolves it, and a read failure resolves it with that failure. It can be polled again after it resolved, for the next occurrence.
    #[must_use = "an occurrence is taken only when the future is polled"]
    pub struct NextEvent<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for NextEvent<'_, P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        type Output = ::core::result::Result<Event, ::ridl_rt::port::ReadError>;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            this.port.wake_on(::ridl_rt::port::Interest::Event(this.iface), cx.waker());
            this.port
                .wake_on(
                    ::ridl_rt::port::Interest::Event(
                        <super::Panel as ::ridl_rt::contract::Interface>::NESTED[0]
                            .number,
                    ),
                    cx.waker(),
                );
            match poll_next_event(&mut *this.port, this.iface) {
                Ok(Some(event)) => ::core::task::Poll::Ready(Ok(event)),
                Ok(None) => ::core::task::Poll::Pending,
                Err(error) => ::core::task::Poll::Ready(Err(error)),
            }
        }
    }
    pub(crate) fn send_dim<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        level: &super::Level,
    ) -> ::core::result::Result<DimCorrelation, ::ridl_rt::port::SendError>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = level;
        <super::PanelDim as ::ridl_rt::contract::Command>::require(__arg)
            .map_err(|()| {
                ::ridl_rt::port::SendError::Contract(
                    ::ridl_rt::error::Contract::PreconditionFailed,
                )
            })?;
        let mut __buf = <super::Level as ::ridl_rt::payload::Payload<
            P::Encoding,
        >>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let bytes = match ::ridl_rt::payload::Ref::<
            super::Level,
            P::Encoding,
        >::encode(__arg, buf) {
            Ok(encoded) => encoded.bytes(),
            Err(::ridl_rt::payload::EncodeError::Contract(__violation)) => {
                return ::core::result::Result::Err(
                    ::ridl_rt::port::SendError::Contract(
                        ::ridl_rt::error::Contract::InvalidValue(__violation),
                    ),
                );
            }
            Err(::ridl_rt::payload::EncodeError::Capacity { needed, available }) => {
                unreachable!(
                    "encoding `Level` needs {} bytes and the argument buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                    needed, available
                )
            }
            Err(_) => unreachable!("encoding `Level` failed"),
        };
        __port
            .command(
                __iface,
                ::ridl_rt::contract::Ordinal(1u32),
                bytes,
                ::core::option::Option::None,
            )
            .map(DimCorrelation)
    }
    pub(crate) fn poll_dim_ack<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        port: &mut P,
        correlation: DimCorrelation,
    ) -> ::core::option::Option<::core::result::Result<(), ::ridl_rt::error::CallError>>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        port.ack(correlation.0)
    }
    pub(crate) fn send_glow<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        at: &super::Level,
    ) -> ::core::result::Result<GlowCorrelation, ::ridl_rt::port::SendError>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = at;
        <super::PanelGlow as ::ridl_rt::contract::Query>::require(__arg)
            .map_err(|()| {
                ::ridl_rt::port::SendError::Contract(
                    ::ridl_rt::error::Contract::PreconditionFailed,
                )
            })?;
        let mut __buf = <super::Level as ::ridl_rt::payload::Payload<
            P::Encoding,
        >>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let bytes = match ::ridl_rt::payload::Ref::<
            super::Level,
            P::Encoding,
        >::encode(__arg, buf) {
            Ok(encoded) => encoded.bytes(),
            Err(::ridl_rt::payload::EncodeError::Contract(__violation)) => {
                return ::core::result::Result::Err(
                    ::ridl_rt::port::SendError::Contract(
                        ::ridl_rt::error::Contract::InvalidValue(__violation),
                    ),
                );
            }
            Err(::ridl_rt::payload::EncodeError::Capacity { needed, available }) => {
                unreachable!(
                    "encoding `Level` needs {} bytes and the argument buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                    needed, available
                )
            }
            Err(_) => unreachable!("encoding `Level` failed"),
        };
        __port
            .query(
                __iface,
                ::ridl_rt::contract::Ordinal(2u32),
                bytes,
                ::core::option::Option::None,
            )
            .map(GlowCorrelation)
    }
    pub(crate) fn poll_glow_reply<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        port: &mut P,
        correlation: GlowCorrelation,
    ) -> ::core::result::Result<
        ::core::option::Option<
            ::core::result::Result<super::Level, ::ridl_rt::error::CallError>,
        >,
        ::ridl_rt::port::ReadError,
    >
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let mut __buf = <super::Level as ::ridl_rt::payload::Payload<
            P::Encoding,
        >>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        match port.reply(correlation.0, buf)? {
            None => Ok(None),
            Some(Err(error)) => Ok(Some(Err(error))),
            Some(Ok(len)) => {
                Ok(
                    Some(
                        match ::ridl_rt::payload::Ref::<
                            super::Level,
                            P::Encoding,
                        >::verify(&buf[..len]) {
                            Ok(checked) => Ok(checked.decode()),
                            Err(::ridl_rt::payload::VerifyError::Contract(violation)) => {
                                Err(
                                    ::ridl_rt::error::CallError::Contract(
                                        ::ridl_rt::error::Contract::InvalidValue(violation),
                                    ),
                                )
                            }
                            Err(_) => {
                                Err(
                                    ::ridl_rt::error::CallError::Transport(
                                        ::ridl_rt::error::Transport::Corrupt,
                                    ),
                                )
                            }
                        },
                    ),
                )
            }
        }
    }
    pub(crate) fn poll_next_event<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource,
    >(
        port: &mut P,
        _iface: ::ridl_rt::contract::InterfaceNo,
    ) -> ::core::result::Result<
        ::core::option::Option<Event>,
        ::ridl_rt::port::ReadError,
    >
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        let mut __buf = <super::Panel as ::ridl_rt::contract::Sizes<
            P::Encoding,
        >>::EVENT_BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let Some(occurrence) = port.next(buf)? else {
            return Ok(None);
        };
        if occurrence.iface
            == <super::Panel as ::ridl_rt::contract::Interface>::NESTED[0].number
        {
            return <super::Widget as super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >>::decode_event(&occurrence, &buf[..occurrence.len])
                .map(|event| Some(Event::Widget(event)));
        }
        Err(
            ::ridl_rt::port::ReadError::Contract(
                ::ridl_rt::error::Contract::UnknownInteraction,
            ),
        )
    }
    ///The provider face of interface `Panel`'s signals and events. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s and `commit` is `ridl_rt::face::Publish`'s, both in scope through `prelude`.
    pub struct Publisher<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > {
        port: ::core::cell::RefCell<W>,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > Publisher<W>
    where
        super::Panel: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        /// The panel's widget.
        ///
        ///Returns a view of nested member `widget`. The view is the nested interface's publisher over this publisher's port, which it borrows for the length of each port call, and it stages signals and raises events under the instance's interface number. Several views may be open at the same time. A commit through a view publishes the values staged under that instance on a port that has a commit of its own for each interface (`SignalWriter::commit_interface`); a port that keeps the default of that method commits every staged value. The commit of this publisher commits every value staged through it and through each of its views.
        pub fn widget(
            &self,
        ) -> super::widget::Publisher<::ridl_rt::port::Borrowed<'_, W>> {
            let number = <super::Panel as ::ridl_rt::contract::Interface>::NESTED[0]
                .number;
            super::widget::Publisher::__ridl_view(
                ::ridl_rt::port::Borrowed::new(&self.port),
                number,
            )
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > Publisher<W> {
        #[allow(dead_code)]
        pub(crate) fn __ridl_view(
            port: W,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) -> Self {
            Publisher {
                port: ::core::cell::RefCell::new(port),
                iface,
            }
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > ::ridl_rt::face::Bind for Publisher<W>
    where
        super::Panel: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        type Port = W;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Panel as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Panel` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: W) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            Publisher {
                port: ::core::cell::RefCell::new(port),
                iface: <super::Panel as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > ::ridl_rt::face::Face for Publisher<W>
    where
        super::Panel: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        type Interface = super::Panel;
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > ::ridl_rt::face::ProviderFace for Publisher<W>
    where
        super::Panel: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {}
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > ::ridl_rt::face::Publish for Publisher<W>
    where
        super::Panel: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        /// Publishes the staged signal changes: every change staged
        /// through this publisher and through each of its views when
        /// this is the publisher of its interface, and only the
        /// changes staged under this instance's interface number
        /// when this is the view of one instance.
        fn commit(&mut self) {
            if self.iface == <super::Panel as ::ridl_rt::contract::Interface>::NUMBER {
                self.port.get_mut().commit()
            } else {
                self.port.get_mut().commit_interface(self.iface)
            }
        }
    }
    /// What an application implements to serve interface `Panel`'s calls.
    ///
    /// An argument is taken by reference because `serve` reads it again when it evaluates a query's `ensure` clauses.
    ///
    /// The calls of an instance of a nested member are served by the provider the member's accessor returns, which implements the nested interface's own `Provider`.
    pub trait Provider {
        /// Dims the panel to a level.
        ///
        ///Serves command `dim`. It returns nothing: a command has no failure the application reports (ridl §6.1). Arguments that break their typl constraints or the `require` clauses never reach it.
        ///
        /// # Rules
        ///
        /// - response within 50000 us
        ///
        /// # Parameters
        ///
        /// - `level`
        ///   - range 0 ..= 100
        fn dim(&mut self, level: &super::Level);
        /// Reads the panel's level at `at`.
        ///
        ///Serves query `glow`. A reply that breaks an `ensure` clause is discarded by `serve`, which settles `ContractBroken` instead.
        ///
        /// # Rules
        ///
        /// - response within 200000 us
        ///
        /// # Parameters
        ///
        /// - `at`
        ///   - range 0 ..= 100
        fn glow(&mut self, at: &super::Level) -> super::Level;
        ///The provider of the instances of nested member `widget`.
        type Widget: super::widget::Provider;
        /// The panel's widget.
        ///
        ///Returns the provider of nested member `widget`, which serves the commands and queries of that instance.
        fn widget(&mut self) -> &mut Self::Widget;
    }
    pub(crate) fn dispatch<H, P>(
        h: &mut H,
        p: &mut P,
        buf: &mut [u8],
        budget: &mut usize,
    ) -> ::core::result::Result<usize, ::ridl_rt::port::ReadError>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler,
        P: Provider,
        super::Panel: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        if buf.len()
            < <super::Panel as ::ridl_rt::contract::Sizes<H::Encoding>>::MAX_BUFFER_SIZE
        {
            return Ok(0);
        }
        let mut settled = 0usize;
        while *budget > 0 {
            let settlement = match h.next_claim(buf) {
                Ok(None) => break,
                Err(::ridl_rt::port::ReadError::ShortClaim { claim, .. }) => {
                    let settlement = h
                        .settle(
                            claim,
                            Err(
                                ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Corrupt,
                                ),
                            ),
                        );
                    if settlement.is_err() {
                        return Ok(settled);
                    }
                    settlement
                }
                Err(error) => return Err(error),
                Ok(Some(claim)) => {
                    if claim.iface
                        == <super::Panel as ::ridl_rt::contract::Interface>::NUMBER
                    {
                        <super::Panel as __ridl_face::__RidlFace<
                            H::Encoding,
                        >>::dispatch_claim(h, p, &claim, buf)
                    } else if claim.iface
                        == <super::Panel as ::ridl_rt::contract::Interface>::NESTED[0]
                            .number
                    {
                        <super::Widget as super::widget::__ridl_face::__RidlFace<
                            H::Encoding,
                        >>::dispatch_claim(h, <P as Provider>::widget(p), &claim, buf)
                    } else {
                        h.settle(
                            claim.id,
                            Err(
                                ::ridl_rt::error::CallError::Contract(
                                    ::ridl_rt::error::Contract::UnknownInteraction,
                                ),
                            ),
                        )
                    }
                }
            };
            *budget -= 1;
            if settlement.is_ok() {
                settled += 1;
            }
        }
        Ok(settled)
    }
    const SERVE_BUDGET: usize = 32;
    /// Serves interface `Panel`'s commands and queries with `p`, over the handler port `h`, and returns the future that does the serving. `Handler::serve` is called with the interface's command and query ordinals when this function runs; a refusal is a future that is ready with `ProviderError::Serve`. Each poll of the future registers its interest in the interface's claims, then takes and settles the claims the handler has, at most 32 in one poll, so that one poll does not hold a single-threaded executor while callers keep sending. A poll that took 32 claims wakes the future's waker and is `Pending`, so the executor polls it again after other tasks have run; a poll that found no claim left before 32 is `Pending` without waking it. Under `ridl_rt::task::noop_waker` that wake is discarded, so a frame loop that polls the future once per frame settles at most 32 claims per frame; a frame loop that polls with `ridl_rt::task::flag_waker` polls again while its flag was set, up to the loop's own limit of polls per frame. The future resolves only when the handler port fails, to `ProviderError::Claim`; every claim settled before the failure stays settled. `h` is held by value and `p` by `&mut` until the future is dropped.
    ///
    /// # Panics
    ///
    /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before `Handler::serve` is called. A program that must not panic makes the same comparison first, `h.catalog() == <Panel as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Panel` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
    ///
    /// # Nested members
    ///
    /// `Handler::serve` is also called under the number of each instance of nested member `widget`, with the nested interface's command and query ordinals, and each poll registers its interest in the claims of each of those numbers. A claim under an instance's number is served by the provider that the member's accessor on `Provider` returns for that instance, as the nested interface's own `serve` would serve it. A refusal of any of those calls is a future that is ready with `ProviderError::Serve`: the calls stop at the first refusal, and the numbers served before it stay registered with the handler, because `Handler` has no call that withdraws a number.
    #[track_caller]
    pub fn serve<H, P>(mut h: H, p: &mut P) -> Serve<'_, H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
        super::Panel: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        check_catalog(::ridl_rt::port::Attached::catalog(&h));
        let state = match h
            .serve(
                <super::Panel as ::ridl_rt::contract::Interface>::NUMBER,
                &[::ridl_rt::contract::Ordinal(1u32), ::ridl_rt::contract::Ordinal(2u32)],
            )
            .and_then(|()| {
                h
                    .serve(
                        <super::Panel as ::ridl_rt::contract::Interface>::NESTED[0]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                        ],
                    )
            })
        {
            Ok(()) => ServeState::Serving,
            Err(error) => ServeState::Refused(error),
        };
        Serve {
            handler: h,
            provider: p,
            buf: <super::Panel as ::ridl_rt::contract::Sizes<H::Encoding>>::CLAIM_BUFFER,
            state,
        }
    }
    ///The future `serve` returns over interface `Panel`. It holds the handler, the provider, and the claim buffer of `<Panel as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the encoding the handler port carries. It never resolves to `Ok`, and polling it again after it resolved panics.
    #[must_use = "claims are served only while the future is polled"]
    pub struct Serve<
        'a,
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    >
    where
        super::Panel: ::ridl_rt::contract::Sizes<H::Encoding>,
    {
        handler: H,
        provider: &'a mut P,
        buf: <super::Panel as ::ridl_rt::contract::Sizes<H::Encoding>>::ClaimBuffer,
        state: ServeState,
    }
    #[derive(Clone, Copy)]
    enum ServeState {
        Refused(::ridl_rt::port::ServeError),
        Serving,
        Done,
    }
    /// `Unpin` whatever `H` is: nothing in the future is pinned, and a
    /// frame loop that stores it in its own state polls it through
    /// `Pin::new`.
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    > ::core::marker::Unpin for Serve<'_, H, P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {}
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    > ::core::future::Future for Serve<'_, H, P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        type Output = ::core::result::Result<
            ::core::convert::Infallible,
            ::ridl_rt::error::ProviderError,
        >;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            match this.state {
                ServeState::Done => panic!("`Serve` polled after completion"),
                ServeState::Refused(error) => {
                    this.state = ServeState::Done;
                    ::core::task::Poll::Ready(
                        Err(::ridl_rt::error::ProviderError::Serve(error)),
                    )
                }
                ServeState::Serving => {
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Panel as ::ridl_rt::contract::Interface>::NUMBER,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Panel as ::ridl_rt::contract::Interface>::NESTED[0]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    let mut budget = SERVE_BUDGET;
                    match dispatch(
                        &mut this.handler,
                        &mut *this.provider,
                        ::core::convert::AsMut::as_mut(&mut this.buf),
                        &mut budget,
                    ) {
                        Ok(_) => {
                            if budget == 0 {
                                cx.waker().wake_by_ref();
                            }
                            ::core::task::Poll::Pending
                        }
                        Err(error) => {
                            this.state = ServeState::Done;
                            ::core::task::Poll::Ready(
                                Err(::ridl_rt::error::ProviderError::Claim(error)),
                            )
                        }
                    }
                }
            }
        }
    }
    pub(crate) mod __ridl_face {
        pub trait __RidlFace<E: ::ridl_rt::encoding::Encoding> {
            fn dispatch_claim<H, Pr: super::Provider>(
                h: &mut H,
                p: &mut Pr,
                claim: &::ridl_rt::port::Claim,
                buf: &mut [u8],
            ) -> ::core::result::Result<(), ::ridl_rt::port::SettleError>
            where
                H: ::ridl_rt::port::Handler + ::ridl_rt::port::Encoded<Encoding = E>;
        }
    }
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Panel
    where
        super::Panel: ::ridl_rt::contract::Sizes<E>,
        super::Level: ::ridl_rt::payload::Payload<E>,
    {
        fn dispatch_claim<H, Pr: Provider>(
            h: &mut H,
            p: &mut Pr,
            claim: &::ridl_rt::port::Claim,
            buf: &mut [u8],
        ) -> ::core::result::Result<(), ::ridl_rt::port::SettleError>
        where
            H: ::ridl_rt::port::Handler + ::ridl_rt::port::Encoded<Encoding = E>,
        {
            match claim.ord {
                ::ridl_rt::contract::Ordinal(1u32) => {
                    let decoded = match ::ridl_rt::payload::Ref::<
                        super::Level,
                        H::Encoding,
                    >::verify(&buf[..claim.len]) {
                        Ok(checked) => Ok(checked.decode()),
                        Err(::ridl_rt::payload::VerifyError::Structure(_)) => {
                            Err(
                                ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Corrupt,
                                ),
                            )
                        }
                        Err(::ridl_rt::payload::VerifyError::Contract(violation)) => {
                            Err(
                                ::ridl_rt::error::CallError::Contract(
                                    ::ridl_rt::error::Contract::InvalidValue(violation),
                                ),
                            )
                        }
                        Err(_) => {
                            Err(
                                ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Corrupt,
                                ),
                            )
                        }
                    };
                    match decoded {
                        Err(error) => h.settle(claim.id, Err(error)),
                        Ok(__arg) => {
                            match <super::PanelDim as ::ridl_rt::contract::Command>::require(
                                &__arg,
                            ) {
                                Err(()) => {
                                    h.settle(
                                        claim.id,
                                        Err(
                                            ::ridl_rt::error::CallError::Contract(
                                                ::ridl_rt::error::Contract::PreconditionFailed,
                                            ),
                                        ),
                                    )
                                }
                                Ok(()) => {
                                    let accepted = h.settle(claim.id, Ok(&[]));
                                    Provider::dim(&mut *p, &__arg);
                                    accepted
                                }
                            }
                        }
                    }
                }
                ::ridl_rt::contract::Ordinal(2u32) => {
                    let decoded = match ::ridl_rt::payload::Ref::<
                        super::Level,
                        H::Encoding,
                    >::verify(&buf[..claim.len]) {
                        Ok(checked) => Ok(checked.decode()),
                        Err(::ridl_rt::payload::VerifyError::Structure(_)) => {
                            Err(
                                ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Corrupt,
                                ),
                            )
                        }
                        Err(::ridl_rt::payload::VerifyError::Contract(violation)) => {
                            Err(
                                ::ridl_rt::error::CallError::Contract(
                                    ::ridl_rt::error::Contract::InvalidValue(violation),
                                ),
                            )
                        }
                        Err(_) => {
                            Err(
                                ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Corrupt,
                                ),
                            )
                        }
                    };
                    match decoded {
                        Err(error) => h.settle(claim.id, Err(error)),
                        Ok(__arg) => {
                            match <super::PanelGlow as ::ridl_rt::contract::Query>::require(
                                &__arg,
                            ) {
                                Err(()) => {
                                    h.settle(
                                        claim.id,
                                        Err(
                                            ::ridl_rt::error::CallError::Contract(
                                                ::ridl_rt::error::Contract::PreconditionFailed,
                                            ),
                                        ),
                                    )
                                }
                                Ok(()) => {
                                    let reply = Provider::glow(&mut *p, &__arg);
                                    match <super::PanelGlow as ::ridl_rt::contract::Query>::ensure(
                                        &__arg,
                                        &reply,
                                    ) {
                                        Err(()) => {
                                            h.settle(
                                                claim.id,
                                                Err(
                                                    ::ridl_rt::error::CallError::Contract(
                                                        ::ridl_rt::error::Contract::ContractBroken,
                                                    ),
                                                ),
                                            )
                                        }
                                        Ok(()) => {
                                            match ::ridl_rt::payload::Ref::<
                                                super::Level,
                                                H::Encoding,
                                            >::encode(&reply, buf) {
                                                Ok(encoded) => {
                                                    let bytes = encoded.bytes();
                                                    match h.settle(claim.id, Ok(bytes)) {
                                                        Err(::ridl_rt::port::SettleError::TooLarge { .. }) => {
                                                            h.settle(
                                                                claim.id,
                                                                Err(
                                                                    ::ridl_rt::error::CallError::Transport(
                                                                        ::ridl_rt::error::Transport::Corrupt,
                                                                    ),
                                                                ),
                                                            )
                                                        }
                                                        settled => settled,
                                                    }
                                                }
                                                Err(
                                                    ::ridl_rt::payload::EncodeError::Contract(__violation),
                                                ) => {
                                                    h.settle(
                                                        claim.id,
                                                        Err(
                                                            ::ridl_rt::error::CallError::Contract(
                                                                ::ridl_rt::error::Contract::InvalidValue(__violation),
                                                            ),
                                                        ),
                                                    )
                                                }
                                                Err(
                                                    ::ridl_rt::payload::EncodeError::Capacity {
                                                        needed,
                                                        available,
                                                    },
                                                ) => {
                                                    unreachable!(
                                                        "encoding `Level` needs {} bytes and the dispatch buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                                                        needed, available
                                                    )
                                                }
                                                Err(_) => unreachable!("encoding `Level` failed"),
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                _ => {
                    h.settle(
                        claim.id,
                        Err(
                            ::ridl_rt::error::CallError::Contract(
                                ::ridl_rt::error::Contract::UnknownInteraction,
                            ),
                        ),
                    )
                }
            }
        }
    }
    ///The traits a consumer of interface `Panel`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `next_event`, `commit`, `with_timeout`, `set_timeout` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
        pub use ::ridl_rt::face::Events;
        pub use ::ridl_rt::face::Publish;
        #[cfg(feature = "std")]
        pub use ::ridl_rt::face::Timeout;
    }
    ///The blocking face of interface `Panel`, under the crate's `std` feature: `Client`, and `serve` when the interface declares a command or a query, as `ridl_rt::task::block_on` over the async face's futures, each bounded by a timeout. What a call does is the future's; this module adds the thread's wait and the timeout.
    #[cfg(feature = "std")]
    pub mod blocking {
        fn __deadline_after(
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::option::Option<::std::time::Instant> {
            timeout.and_then(|timeout| ::std::time::Instant::now().checked_add(timeout))
        }
        ///The blocking consumer face of interface `Panel`: the async `Client` with a timeout, over the same ports. Every call is `ridl_rt::task::block_on` over the async call's future, so a call parks the calling thread until its outcome or this client's timeout. The port measures the bound of a sent call and ends the call with the expired outcome when it decides that the call is lost; a runtime that also wakes the waiter then ends a blocking call with no client timeout. `ridl-loopback` expires a call only when it is read and wakes nobody when its clock is advanced, so over it a call that no provider serves returns only at this client's timeout. The timeout is `None` until `with_timeout` or `set_timeout` sets it, and with none a call returns only with its outcome, or with the expired outcome of a port that decides the call is lost and wakes the waiter. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `with_timeout` and `set_timeout` are `ridl_rt::face::Timeout`'s, `next_event` is `ridl_rt::face::Events`'s, all in scope through the parent module's `prelude`.
        pub struct Client<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > {
            inner: super::Client<P>,
            timeout: ::core::option::Option<::std::time::Duration>,
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > Client<P>
        where
            super::super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            /// Dims the panel to a level.
            ///
            ///Sends command `dim` and waits for its outcome, as `block_on` over `Client::dim`. At this client's timeout a call that was never sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, and one that was sent is `Transport::Undelivered`, which this client answers because its timeout ended the wait; the port may expire the call earlier, at the member's bound. Either way nothing is left waiting at the port.
            ///
            /// # Rules
            ///
            /// - response within 50000 us
            ///
            /// # Parameters
            ///
            /// - `level`
            ///   - range 0 ..= 100
            pub fn dim(
                &mut self,
                level: super::super::Level,
            ) -> ::core::result::Result<(), ::ridl_rt::error::ClientError> {
                let __deadline = __deadline_after(self.timeout);
                let mut __call = super::Client::dim(&mut self.inner, level);
                match ::ridl_rt::task::block_on(&mut __call, __deadline) {
                    Some(outcome) => outcome,
                    None if __call.sent() => {
                        Err(
                            ::ridl_rt::error::ClientError::Call(
                                ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Undelivered,
                                ),
                            ),
                        )
                    }
                    None => {
                        Err(
                            ::ridl_rt::error::ClientError::Send(
                                ::ridl_rt::port::SendError::Busy,
                            ),
                        )
                    }
                }
            }
            /// Reads the panel's level at `at`.
            ///
            ///Sends query `glow` and waits for its outcome, as `block_on` over `Client::glow`. At this client's timeout a call that was never sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, and one that was sent is `Transport::Timeout`, which this client answers because its timeout ended the wait; the port may expire the call earlier, at the member's bound. Either way nothing is left waiting at the port.
            ///
            /// # Rules
            ///
            /// - response within 200000 us
            ///
            /// # Parameters
            ///
            /// - `at`
            ///   - range 0 ..= 100
            pub fn glow(
                &mut self,
                at: super::super::Level,
            ) -> ::core::result::Result<
                super::super::Level,
                ::ridl_rt::error::ClientError,
            > {
                let __deadline = __deadline_after(self.timeout);
                let mut __call = super::Client::glow(&mut self.inner, at);
                match ::ridl_rt::task::block_on(&mut __call, __deadline) {
                    Some(outcome) => outcome,
                    None if __call.sent() => {
                        Err(
                            ::ridl_rt::error::ClientError::Call(
                                ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Timeout,
                                ),
                            ),
                        )
                    }
                    None => {
                        Err(
                            ::ridl_rt::error::ClientError::Send(
                                ::ridl_rt::port::SendError::Busy,
                            ),
                        )
                    }
                }
            }
            /// The panel's widget.
            ///
            ///Returns a view of nested member `widget`, as `super::Client::widget` does. The view is the nested interface's blocking client, with this client's timeout.
            pub fn widget(
                &self,
            ) -> super::super::widget::blocking::Client<
                ::ridl_rt::port::Borrowed<'_, P>,
            > {
                super::super::widget::blocking::Client::__ridl_view(
                    super::Client::widget(&self.inner),
                    self.timeout,
                )
            }
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > Client<P> {
            #[allow(dead_code)]
            pub(crate) fn __ridl_view(
                inner: super::Client<P>,
                timeout: ::core::option::Option<::std::time::Duration>,
            ) -> Self {
                Client { inner, timeout }
            }
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Bind for Client<P>
        where
            super::super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            type Port = P;
            /// Binds the face to a port, with no timeout. The port is held by value: pass a handle, or a `&mut` borrow of one.
            ///
            /// # Panics
            ///
            /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::Client`'s `new`. A program that must not panic makes the same comparison first, `port.catalog() == <Panel as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Panel` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
            #[track_caller]
            fn new(port: P) -> Self {
                Client {
                    inner: <super::Client<P> as ::ridl_rt::face::Bind>::new(port),
                    timeout: None,
                }
            }
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Face for Client<P>
        where
            super::super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            type Interface = super::super::Panel;
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::ConsumerFace for Client<P>
        where
            super::super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {}
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Timeout for Client<P>
        where
            super::super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            /// Sets the timeout every waiting method of this client is
            /// bounded by, and returns the client. A timeout shorter than a
            /// member's `max` is accepted, and ends the call first; a longer
            /// one ends an unserved call at `max` only on a runtime that
            /// expires the call at its deadline and wakes it.
            fn with_timeout(mut self, timeout: ::std::time::Duration) -> Self {
                self.timeout = Some(timeout);
                self
            }
            /// Sets or clears the timeout every waiting method of this
            /// client is bounded by.
            fn set_timeout(
                &mut self,
                timeout: ::core::option::Option<::std::time::Duration>,
            ) {
                self.timeout = timeout;
            }
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Events for Client<P>
        where
            super::super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            type Next<'a> = ::core::result::Result<
                ::core::option::Option<super::Event>,
                ::ridl_rt::port::ReadError,
            >
            where
                Self: 'a;
            ///Waits for the next occurrence of any subscribed event of interface `Panel` and returns it, routed to its variant by ordinal, or `Ok(None)` when this client's timeout passes first. With no timeout it returns only with an occurrence or a read failure. It is `block_on` over the async client's `ridl_rt::face::Events::next_event`.
            fn next_event(
                &mut self,
            ) -> ::core::result::Result<
                ::core::option::Option<super::Event>,
                ::ridl_rt::port::ReadError,
            > {
                let __deadline = __deadline_after(self.timeout);
                let mut __next = ::ridl_rt::face::Events::next_event(&mut self.inner);
                match ::ridl_rt::task::block_on(&mut __next, __deadline) {
                    Some(Ok(event)) => Ok(Some(event)),
                    Some(Err(error)) => Err(error),
                    None => Ok(None),
                }
            }
        }
        /// Serves interface `Panel`'s commands and queries with `p`, over the handler port `h`, on the calling thread, until the handler port fails or `timeout` passes: it is `block_on` over `serve`. A failure is returned as `serve`'s future resolves to it; the timeout is `Ok(())`, so a loop that also does other work can call this repeatedly. With `None` it returns only on a failure. `h` is dropped when this returns.
        ///
        /// # Panics
        ///
        /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::serve`. A program that must not panic makes the same comparison first, `h.catalog() == <Panel as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Panel` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        pub fn serve<H, P>(
            h: H,
            p: &mut P,
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::result::Result<(), ::ridl_rt::error::ProviderError>
        where
            H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
                + ::ridl_rt::port::Wakeable,
            P: super::Provider,
            super::super::Panel: ::ridl_rt::contract::Sizes<H::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                H::Encoding,
            >,
        {
            let __deadline = __deadline_after(timeout);
            let mut __serve = super::serve(h, p);
            match ::ridl_rt::task::block_on(&mut __serve, __deadline) {
                Some(Ok(never)) => match never {}
                Some(Err(error)) => Err(error),
                None => Ok(()),
            }
        }
    }
}
