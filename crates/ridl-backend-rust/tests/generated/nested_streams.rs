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
/// One reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Reading {
    /// The level read.
    ///
    /// # Rules
    ///
    /// - range 0 ..= 100
    pub level: Level,
}
#[allow(clippy::derivable_impls)]
impl ::core::default::Default for Reading {
    fn default() -> Self {
        Reading {
            level: <Level as ::core::default::Default>::default(),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WidgetPutParams {}
#[allow(clippy::derivable_impls)]
impl ::core::default::Default for WidgetPutParams {
    fn default() -> Self {
        WidgetPutParams {}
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
/// A `Reading` value in FlatBuffers bytes, read in place without copying it.
///
/// A scalar, a string, a byte sequence and a nested table are
/// read in place and allocate nothing. A union and a collection
/// are decoded on access instead: a union's arms and a
/// collection's elements have no one view type to hand back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(deprecated)]
pub struct ReadingFbView<'a> {
    pub(crate) buf: &'a [::core::primitive::u8],
    pub(crate) table: ::core::primitive::usize,
}
#[allow(deprecated)]
impl<'a> ::ridl_rt::payload::View<'a> for ReadingFbView<'a> {
    fn bytes(&self) -> &'a [::core::primitive::u8] {
        self.buf
    }
}
#[allow(deprecated)]
impl<'a> ReadingFbView<'a> {
    /// Reads `Reading`'s `level` field in place.
    pub fn level(&self) -> Level {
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
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_encode_Reading(
    value: &Reading,
    builder: &mut ::ridl_rt::flatbuffers::Builder<'_>,
) -> ::core::result::Result<
    ::ridl_rt::flatbuffers::Pos,
    ::ridl_rt::payload::EncodeError,
> {
    let mut __fields = [::ridl_rt::flatbuffers::TableField {
        slot: 0u16,
        offset: 4u16,
        value: ::ridl_rt::flatbuffers::Field::Bool(false),
    }; 1usize];
    let mut __n = 0usize;
    __fields[__n] = ::ridl_rt::flatbuffers::TableField {
        slot: 0u16,
        offset: 4u16,
        value: {
            let __s = value.level;
            ::ridl_rt::flatbuffers::Field::U8(__s.get() as ::core::primitive::u8)
        },
    };
    __n += 1;
    builder.push_table(5usize, 4usize, 1u16, &__fields[..__n])
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_verify_Reading(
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
pub(crate) fn __ridl_fb_decode_Reading(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> Reading {
    Reading {
        level: match ::ridl_rt::flatbuffers::field(buf, table, 0u16, 1usize) {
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
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for Reading {
    /// The largest FlatBuffers buffer any legal `Reading` encodes to: 43 bytes.
    const MAX_SIZE: ::core::primitive::usize = 43usize;
    type Buffer = [::core::primitive::u8; 43usize];
    const BUFFER: Self::Buffer = [0u8; 43usize];
    type View<'a> = ReadingFbView<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, ReadingFbView<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let mut builder = ::ridl_rt::flatbuffers::Builder::new(out);
        let __root = __ridl_fb_encode_Reading(self, &mut builder)?;
        let bytes = builder.finish(__root, 8usize)?;
        let table = ::ridl_rt::flatbuffers::root(bytes).unwrap_or(0usize);
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: ReadingFbView { buf: bytes, table },
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<ReadingFbView<'_>, ::ridl_rt::payload::VerifyError> {
        let table = ::ridl_rt::flatbuffers::root(buf)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        __ridl_fb_verify_Reading(buf, table)?;
        ::core::result::Result::Ok(ReadingFbView { buf, table })
    }
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::FlatBuffers>,
    ) -> Self {
        let __view = r.view();
        __ridl_fb_decode_Reading(__view.buf, __view.table)
    }
}
/// A `WidgetPutParams` value in FlatBuffers bytes, read in place without copying it.
///
/// A scalar, a string, a byte sequence and a nested table are
/// read in place and allocate nothing. A union and a collection
/// are decoded on access instead: a union's arms and a
/// collection's elements have no one view type to hand back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(deprecated)]
pub struct WidgetPutParamsFbView<'a> {
    pub(crate) buf: &'a [::core::primitive::u8],
    pub(crate) table: ::core::primitive::usize,
}
#[allow(deprecated)]
impl<'a> ::ridl_rt::payload::View<'a> for WidgetPutParamsFbView<'a> {
    fn bytes(&self) -> &'a [::core::primitive::u8] {
        self.buf
    }
}
#[allow(deprecated)]
impl<'a> WidgetPutParamsFbView<'a> {}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_encode_WidgetPutParams(
    _value: &WidgetPutParams,
    builder: &mut ::ridl_rt::flatbuffers::Builder<'_>,
) -> ::core::result::Result<
    ::ridl_rt::flatbuffers::Pos,
    ::ridl_rt::payload::EncodeError,
> {
    builder.push_table(4usize, 4usize, 0u16, &[])
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_verify_WidgetPutParams(
    _buf: &[::core::primitive::u8],
    _table: ::core::primitive::usize,
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_decode_WidgetPutParams(
    _buf: &[::core::primitive::u8],
    _table: ::core::primitive::usize,
) -> WidgetPutParams {
    WidgetPutParams {}
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for WidgetPutParams {
    /// The largest FlatBuffers buffer any legal `WidgetPutParams` encodes to: 33 bytes.
    const MAX_SIZE: ::core::primitive::usize = 33usize;
    type Buffer = [::core::primitive::u8; 33usize];
    const BUFFER: Self::Buffer = [0u8; 33usize];
    type View<'a> = WidgetPutParamsFbView<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, WidgetPutParamsFbView<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let mut builder = ::ridl_rt::flatbuffers::Builder::new(out);
        let __root = __ridl_fb_encode_WidgetPutParams(self, &mut builder)?;
        let bytes = builder.finish(__root, 8usize)?;
        let table = ::ridl_rt::flatbuffers::root(bytes).unwrap_or(0usize);
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: WidgetPutParamsFbView {
                buf: bytes,
                table,
            },
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<
        WidgetPutParamsFbView<'_>,
        ::ridl_rt::payload::VerifyError,
    > {
        let table = ::ridl_rt::flatbuffers::root(buf)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        __ridl_fb_verify_WidgetPutParams(buf, table)?;
        ::core::result::Result::Ok(WidgetPutParamsFbView {
            buf,
            table,
        })
    }
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::FlatBuffers>,
    ) -> Self {
        let __view = r.view();
        __ridl_fb_decode_WidgetPutParams(__view.buf, __view.table)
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
pub(crate) fn __ridl_pb_len_Reading(value: &Reading) -> ::core::primitive::usize {
    let mut __n = 0usize;
    {
        let __s = value.level;
        let __r = __s.get() as ::core::primitive::u64;
        if __r != 0 {
            __n = __n.saturating_add(1usize + ::ridl_rt::proto3::varint_len(__r));
        }
    }
    __n
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_encode_Reading(
    value: &Reading,
    writer: &mut ::ridl_rt::proto3::Writer<'_>,
) -> ::core::result::Result<(), ::ridl_rt::payload::EncodeError> {
    {
        let __s = value.level;
        let __r = __s.get() as ::core::primitive::u64;
        if __r != 0 {
            writer.tag(1u32, ::ridl_rt::proto3::WireType::Varint);
            writer.varint(__r);
        }
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_verify_Reading(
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
pub(crate) fn __ridl_pb_decode_Reading(buf: &[::core::primitive::u8]) -> Reading {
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
    Reading { level: __f0 }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for Reading {
    /// The largest proto3 message any legal `Reading` encodes to: 6 bytes.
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
        let __needed = __ridl_pb_len_Reading(self);
        ::ridl_rt::proto3::check_capacity(__needed, out)?;
        let mut __writer = ::ridl_rt::proto3::Writer::new(out);
        __ridl_pb_encode_Reading(self, &mut __writer)?;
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
        __ridl_pb_verify_Reading(buf)?;
        ::core::result::Result::Ok(::ridl_rt::proto3::Verified::new(buf))
    }
    #[allow(clippy::collapsible_if)]
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::Proto3>,
    ) -> Self {
        __ridl_pb_decode_Reading(::ridl_rt::payload::View::bytes(r.view()))
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_len_WidgetPutParams(
    _value: &WidgetPutParams,
) -> ::core::primitive::usize {
    0usize
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_encode_WidgetPutParams(
    _value: &WidgetPutParams,
    _writer: &mut ::ridl_rt::proto3::Writer<'_>,
) -> ::core::result::Result<(), ::ridl_rt::payload::EncodeError> {
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_verify_WidgetPutParams(
    buf: &[::core::primitive::u8],
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    let mut __reader = ::ridl_rt::proto3::Reader::new(buf);
    while let ::core::option::Option::Some(__field) = __reader.next() {
        __field.map_err(::ridl_rt::payload::VerifyError::Structure)?;
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_decode_WidgetPutParams(
    _buf: &[::core::primitive::u8],
) -> WidgetPutParams {
    WidgetPutParams {}
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for WidgetPutParams {
    /// The largest proto3 message any legal `WidgetPutParams` encodes to: 0 bytes.
    const MAX_SIZE: ::core::primitive::usize = 0usize;
    type Buffer = [::core::primitive::u8; 0usize];
    const BUFFER: Self::Buffer = [0u8; 0usize];
    type View<'a> = ::ridl_rt::proto3::Verified<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, ::ridl_rt::proto3::Verified<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let __needed = __ridl_pb_len_WidgetPutParams(self);
        ::ridl_rt::proto3::check_capacity(__needed, out)?;
        let mut __writer = ::ridl_rt::proto3::Writer::new(out);
        __ridl_pb_encode_WidgetPutParams(self, &mut __writer)?;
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
        __ridl_pb_verify_WidgetPutParams(buf)?;
        ::core::result::Result::Ok(::ridl_rt::proto3::Verified::new(buf))
    }
    #[allow(clippy::collapsible_if)]
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::Proto3>,
    ) -> Self {
        __ridl_pb_decode_WidgetPutParams(::ridl_rt::payload::View::bytes(r.view()))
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
        name: "nested.streams",
        hash: ::ridl_rt::contract::CatalogHash([
            37, 95, 227, 188, 6, 152, 136, 6, 92, 71, 204, 150, 189, 103, 183, 131, 123,
            35, 241, 120, 136, 9, 121, 93, 21, 122, 97, 51, 223, 74, 217, 192,
        ]),
    };
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(
        22,
    );
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Widget";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(1),
            kind: ::ridl_rt::contract::Kind::Query,
            name: "history",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(1000000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Level",
                },
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "<Reading>",
                },
            ],
            streams: &[
                ::ridl_rt::contract::StreamInfo {
                    no: ::ridl_rt::contract::StreamNo(0),
                    form: ::ridl_rt::contract::StreamForm::Elements,
                    element: "nested.streams.Reading",
                },
            ],
        },
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(2),
            kind: ::ridl_rt::contract::Kind::Query,
            name: "raw",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(1000000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Level",
                },
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "<bytes>",
                },
            ],
            streams: &[
                ::ridl_rt::contract::StreamInfo {
                    no: ::ridl_rt::contract::StreamNo(0),
                    form: ::ridl_rt::contract::StreamForm::Bytes,
                    element: "",
                },
            ],
        },
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(3),
            kind: ::ridl_rt::contract::Kind::Query,
            name: "log",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(1000000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Level",
                },
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "<string>",
                },
            ],
            streams: &[
                ::ridl_rt::contract::StreamInfo {
                    no: ::ridl_rt::contract::StreamNo(0),
                    form: ::ridl_rt::contract::StreamForm::Text,
                    element: "",
                },
            ],
        },
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(4),
            kind: ::ridl_rt::contract::Kind::Command,
            name: "put",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(1000000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "WidgetPutParams",
                },
            ],
            streams: &[
                ::ridl_rt::contract::StreamInfo {
                    no: ::ridl_rt::contract::StreamNo(1),
                    form: ::ridl_rt::contract::StreamForm::Bytes,
                    element: "",
                },
            ],
        },
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(5),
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
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Widget {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
        <WidgetPutParams as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<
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
            <WidgetPutParams as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Level as ::ridl_rt::payload::Payload<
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
    const EVENT_SOURCE_BUFFER_SIZE: ::core::primitive::usize = 0usize;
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
        <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
        <WidgetPutParams as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::Proto3,
        >>::MAX_SIZE as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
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
            <WidgetPutParams as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE,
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
    const EVENT_SOURCE_BUFFER_SIZE: ::core::primitive::usize = 0usize;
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
pub struct WidgetHistory;
impl ::ridl_rt::contract::Interaction for WidgetHistory {
    type Iface = Widget;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Widget as ::ridl_rt::contract::Interface>::MEMBERS[0];
    const ROW: ::core::primitive::usize = 0;
}
impl ::ridl_rt::contract::Query for WidgetHistory {
    type Args = Level;
    type Reply = ();
    fn require(_args: &Self::Args) -> ::core::result::Result<(), ()> {
        ::core::result::Result::Ok(())
    }
    fn ensure(_args: &Self::Args, _reply: &()) -> ::core::result::Result<(), ()> {
        Ok(())
    }
}
#[doc(hidden)]
pub struct WidgetRaw;
impl ::ridl_rt::contract::Interaction for WidgetRaw {
    type Iface = Widget;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Widget as ::ridl_rt::contract::Interface>::MEMBERS[1];
    const ROW: ::core::primitive::usize = 1;
}
impl ::ridl_rt::contract::Query for WidgetRaw {
    type Args = Level;
    type Reply = ();
    fn require(_args: &Self::Args) -> ::core::result::Result<(), ()> {
        ::core::result::Result::Ok(())
    }
    fn ensure(_args: &Self::Args, _reply: &()) -> ::core::result::Result<(), ()> {
        Ok(())
    }
}
#[doc(hidden)]
pub struct WidgetLog;
impl ::ridl_rt::contract::Interaction for WidgetLog {
    type Iface = Widget;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Widget as ::ridl_rt::contract::Interface>::MEMBERS[2];
    const ROW: ::core::primitive::usize = 2;
}
impl ::ridl_rt::contract::Query for WidgetLog {
    type Args = Level;
    type Reply = ();
    fn require(_args: &Self::Args) -> ::core::result::Result<(), ()> {
        ::core::result::Result::Ok(())
    }
    fn ensure(_args: &Self::Args, _reply: &()) -> ::core::result::Result<(), ()> {
        Ok(())
    }
}
#[doc(hidden)]
pub struct WidgetPut;
impl ::ridl_rt::contract::Interaction for WidgetPut {
    type Iface = Widget;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Widget as ::ridl_rt::contract::Interface>::MEMBERS[3];
    const ROW: ::core::primitive::usize = 3;
}
impl ::ridl_rt::contract::Command for WidgetPut {
    type Args = WidgetPutParams;
    fn require(_args: &Self::Args) -> ::core::result::Result<(), ()> {
        ::core::result::Result::Ok(())
    }
}
#[doc(hidden)]
pub struct WidgetSetLevel;
impl ::ridl_rt::contract::Interaction for WidgetSetLevel {
    type Iface = Widget;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Widget as ::ridl_rt::contract::Interface>::MEMBERS[4];
    const ROW: ::core::primitive::usize = 4;
}
impl ::ridl_rt::contract::Command for WidgetSetLevel {
    type Args = Level;
    fn require(_args: &Self::Args) -> ::core::result::Result<(), ()> {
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
        name: "nested.streams",
        hash: ::ridl_rt::contract::CatalogHash([
            37, 95, 227, 188, 6, 152, 136, 6, 92, 71, 204, 150, 189, 103, 183, 131, 123,
            35, 241, 120, 136, 9, 121, 93, 21, 122, 97, 51, 223, 74, 217, 192,
        ]),
    };
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(1);
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Screen";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[];
    const NESTED: &'static [::ridl_rt::contract::NestedInstance] = &[
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(2),
            "Screen.other",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(3),
            "Screen.slots.0",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(4),
            "Screen.slots.1",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Screen {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[];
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
    const RESERVATIONS: &'static [::core::primitive::u64] = &[];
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
pub struct ScreenSlots;
impl ::ridl_rt::contract::NestedMember for ScreenSlots {
    type Outer = Screen;
    type Iface = Widget;
    const INSTANCES: &'static [::ridl_rt::contract::InterfaceNo] = &[
        ::ridl_rt::contract::InterfaceNo(3),
        ::ridl_rt::contract::InterfaceNo(4),
    ];
}
#[doc(hidden)]
pub struct ScreenOther;
impl ::ridl_rt::contract::NestedMember for ScreenOther {
    type Outer = Screen;
    type Iface = Widget;
    const INSTANCES: &'static [::ridl_rt::contract::InterfaceNo] = &[
        ::ridl_rt::contract::InterfaceNo(2),
    ];
}
/// Descriptor for interface `Wall`: its catalog, number, name and members, as `ridl_rt::contract::Interface`.
///
/// Its size table in FlatBuffers is `<Wall as Sizes<FlatBuffers>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
///
/// Its size table in proto3 is `<Wall as Sizes<Proto3>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
pub struct Wall;
impl ::ridl_rt::contract::Interface for Wall {
    const CATALOG: &'static ::ridl_rt::contract::CatalogRef = &::ridl_rt::contract::CatalogRef {
        name: "nested.streams",
        hash: ::ridl_rt::contract::CatalogHash([
            37, 95, 227, 188, 6, 152, 136, 6, 92, 71, 204, 150, 189, 103, 183, 131, 123,
            35, 241, 120, 136, 9, 121, 93, 21, 122, 97, 51, 223, 74, 217, 192,
        ]),
    };
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(5);
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Wall";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[];
    const NESTED: &'static [::ridl_rt::contract::NestedInstance] = &[
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(6),
            "Wall.tiles.0",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(7),
            "Wall.tiles.1",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(8),
            "Wall.tiles.2",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(9),
            "Wall.tiles.3",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(10),
            "Wall.tiles.4",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(11),
            "Wall.tiles.5",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(12),
            "Wall.tiles.6",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(13),
            "Wall.tiles.7",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(14),
            "Wall.tiles.8",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(15),
            "Wall.tiles.9",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(16),
            "Wall.tiles.10",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(17),
            "Wall.tiles.11",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(18),
            "Wall.tiles.12",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(19),
            "Wall.tiles.13",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(20),
            "Wall.tiles.14",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(21),
            "Wall.tiles.15",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Wall {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[];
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
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::Proto3> for Wall {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[];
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
pub struct WallTiles;
impl ::ridl_rt::contract::NestedMember for WallTiles {
    type Outer = Wall;
    type Iface = Widget;
    const INSTANCES: &'static [::ridl_rt::contract::InterfaceNo] = &[
        ::ridl_rt::contract::InterfaceNo(6),
        ::ridl_rt::contract::InterfaceNo(7),
        ::ridl_rt::contract::InterfaceNo(8),
        ::ridl_rt::contract::InterfaceNo(9),
        ::ridl_rt::contract::InterfaceNo(10),
        ::ridl_rt::contract::InterfaceNo(11),
        ::ridl_rt::contract::InterfaceNo(12),
        ::ridl_rt::contract::InterfaceNo(13),
        ::ridl_rt::contract::InterfaceNo(14),
        ::ridl_rt::contract::InterfaceNo(15),
        ::ridl_rt::contract::InterfaceNo(16),
        ::ridl_rt::contract::InterfaceNo(17),
        ::ridl_rt::contract::InterfaceNo(18),
        ::ridl_rt::contract::InterfaceNo(19),
        ::ridl_rt::contract::InterfaceNo(20),
        ::ridl_rt::contract::InterfaceNo(21),
    ];
}
/// One widget of a screen.
///
///The generated interaction face of interface `Widget`.
#[allow(clippy::module_inception)]
pub mod widget {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct PutCorrelation(pub ::ridl_rt::port::Correlation);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct SetLevelCorrelation(pub ::ridl_rt::port::Correlation);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct HistoryCorrelation(pub ::ridl_rt::port::Correlation);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct RawCorrelation(pub ::ridl_rt::port::Correlation);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct LogCorrelation(pub ::ridl_rt::port::Correlation);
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
    ///The consumer face of interface `Widget`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, in scope through `prelude`.
    pub struct Client<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: ::core::cell::RefCell<P>,
        upload: UploadState,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > Client<P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        /// Stores bytes.
        ///
        ///Sends the command and returns its acknowledgment future and parameter sink. The values share this client's port until both are dropped. The deadline of the call is handed to the port with `Caller::expire_at` when the send succeeds, and the acknowledgment resolves only to the outcome the port returns. The acknowledgment reports delivery, independently of later stream refusal. Dropping an unfinished sink interrupts the stream. An empty sink is locally ready; peer refusal is read from the next push or end.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `data`
        pub fn put(
            &mut self,
            args: super::WidgetPutParams,
        ) -> (PutCall<'_, P>, PutSink<'_, P>) {
            let __arg = args;
            self.upload = UploadState::new();
            let deadline = <super::WidgetPut as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.borrow().now().0.saturating_add(max.0),
                ));
            let mut pending = None;
            let sent = send_put(&mut *self.port.borrow_mut(), self.iface, &__arg);
            match sent {
                Ok(c) => {
                    self.upload.correlation.set(Some(c.0));
                    if let Some(deadline) = deadline {
                        self.port.borrow_mut().expire_at(c.0, deadline);
                    }
                }
                Err(::ridl_rt::port::SendError::Busy) => pending = Some(__arg),
                Err(e) => {
                    self.upload.error.set(Some(::ridl_rt::error::ClientError::Send(e)));
                    self.upload.call_error.set(self.upload.error.get());
                }
            }
            (
                PutCall {
                    port: &self.port,
                    state: &self.upload,
                    iface: self.iface,
                    pending,
                    deadline,
                    done: false,
                },
                PutSink {
                    port: &self.port,
                    state: &self.upload,
                },
            )
        }
        /// Sets the level.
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
                    self.port.get_mut().now().0.saturating_add(max.0),
                ));
            let phase = match send_set_level(self.port.get_mut(), self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            self.port.get_mut(),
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
                port: self.port.get_mut(),
                iface: self.iface,
                phase,
                deadline,
            }
        }
        /// Reads the last `count` levels.
        ///
        /// Sends query `history` and returns its future, which resolves to the reply stream, `HistoryStream`, once the first element or the end of the stream arrived. The call is sent when this method runs, not when the future is first polled. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `count`
        ///   - range 0 ..= 100
        pub fn history(&mut self, count: super::Level) -> HistoryCall<'_, P> {
            let __arg = count;
            let deadline = <super::WidgetHistory as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.get_mut().now().0.saturating_add(max.0),
                ));
            let phase = match send_history(self.port.get_mut(), self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            self.port.get_mut(),
                            correlation.0,
                            deadline,
                        );
                    }
                    HistoryPhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => HistoryPhase::Unsent(__arg),
                Err(error) => HistoryPhase::Failed(error),
            };
            HistoryCall {
                port: Some(self.port.get_mut()),
                iface: self.iface,
                phase,
                deadline,
            }
        }
        /// Reads `count` bytes.
        ///
        /// Sends query `raw` and returns its future, which resolves to the reply stream, `RawStream`, once the first element or the end of the stream arrived. The call is sent when this method runs, not when the future is first polled. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `count`
        ///   - range 0 ..= 100
        pub fn raw(&mut self, count: super::Level) -> RawCall<'_, P> {
            let __arg = count;
            let deadline = <super::WidgetRaw as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.get_mut().now().0.saturating_add(max.0),
                ));
            let phase = match send_raw(self.port.get_mut(), self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            self.port.get_mut(),
                            correlation.0,
                            deadline,
                        );
                    }
                    RawPhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => RawPhase::Unsent(__arg),
                Err(error) => RawPhase::Failed(error),
            };
            RawCall {
                port: Some(self.port.get_mut()),
                iface: self.iface,
                phase,
                deadline,
            }
        }
        /// Reads `count` lines.
        ///
        /// Sends query `log` and returns its future, which resolves to the reply stream, `LogStream`, once the first element or the end of the stream arrived. The call is sent when this method runs, not when the future is first polled. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `count`
        ///   - range 0 ..= 100
        pub fn log(&mut self, count: super::Level) -> LogCall<'_, P> {
            let __arg = count;
            let deadline = <super::WidgetLog as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.get_mut().now().0.saturating_add(max.0),
                ));
            let phase = match send_log(self.port.get_mut(), self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            self.port.get_mut(),
                            correlation.0,
                            deadline,
                        );
                    }
                    LogPhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => LogPhase::Unsent(__arg),
                Err(error) => LogPhase::Failed(error),
            };
            LogCall {
                port: Some(self.port.get_mut()),
                iface: self.iface,
                phase,
                deadline,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > Client<P> {
        #[allow(dead_code)]
        pub(crate) fn __ridl_view(
            port: P,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) -> Self {
            Client {
                port: ::core::cell::RefCell::new(port),
                upload: UploadState::new(),
                iface,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Bind for Client<P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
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
            Client {
                port: ::core::cell::RefCell::new(port),
                upload: UploadState::new(),
                iface: <super::Widget as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Interface = super::Widget;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {}
    struct UploadState {
        call_waker: ::core::cell::Cell<Option<::core::task::Waker>>,
        sink_waker: ::core::cell::Cell<Option<::core::task::Waker>>,
        reply_bound: ::core::cell::Cell<Option<::ridl_rt::sample::Duration>>,
        reply_stream: ::core::cell::Cell<bool>,
        correlation: ::core::cell::Cell<Option<::ridl_rt::port::Correlation>>,
        ack: ::core::cell::Cell<bool>,
        call_error: ::core::cell::Cell<Option<::ridl_rt::error::ClientError>>,
        ended: ::core::cell::Cell<bool>,
        forgotten: ::core::cell::Cell<bool>,
        error: ::core::cell::Cell<Option<::ridl_rt::error::ClientError>>,
    }
    impl UploadState {
        fn new() -> Self {
            Self {
                call_waker: ::core::cell::Cell::new(None),
                sink_waker: ::core::cell::Cell::new(None),
                reply_bound: ::core::cell::Cell::new(None),
                reply_stream: ::core::cell::Cell::new(false),
                call_error: ::core::cell::Cell::new(None),
                correlation: ::core::cell::Cell::new(None),
                ack: ::core::cell::Cell::new(false),
                ended: ::core::cell::Cell::new(false),
                forgotten: ::core::cell::Cell::new(false),
                error: ::core::cell::Cell::new(None),
            }
        }
        fn wake(&self) {
            if let Some(waker) = self.call_waker.take() {
                waker.wake();
            }
            if let Some(waker) = self.sink_waker.take() {
                waker.wake();
            }
        }
        fn forget<P: ::ridl_rt::port::Caller>(&self, port: &::core::cell::RefCell<P>) {
            self.wake();
            match self.correlation.get() {
                Some(c) if !self.forgotten.replace(true) => port.borrow_mut().forget(c),
                _ => {}
            }
        }
    }
    fn upload_push_error(
        error: ::ridl_rt::port::PushError,
    ) -> ::ridl_rt::error::ClientError {
        ::ridl_rt::error::ClientError::Call(
            match error {
                ::ridl_rt::port::PushError::Failed(e) => e,
                _ => {
                    ::ridl_rt::error::CallError::Transport(
                        ::ridl_rt::error::Transport::Interrupted,
                    )
                }
            },
        )
    }
    ///The delivery acknowledgment of a command with a parameter stream. Dropping it before acknowledgment forgets the call. Completion leaves an open sink usable.
    #[must_use]
    pub struct PutCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > {
        port: &'a ::core::cell::RefCell<P>,
        state: &'a UploadState,
        iface: ::ridl_rt::contract::InterfaceNo,
        pending: Option<super::WidgetPutParams>,
        deadline: Option<::ridl_rt::sample::Timestamp>,
        done: bool,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::core::marker::Unpin for PutCall<'_, P> {}
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for PutCall<'_, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = Result<(), ::ridl_rt::error::ClientError>;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            this.state.call_waker.take();
            assert!(! this.done, "call polled after completion");
            if let Some(error) = this.state.call_error.get() {
                this.pending = None;
                this.done = true;
                return ::core::task::Poll::Ready(Err(error));
            }
            if this.pending.is_some()
                && this
                    .deadline
                    .is_some_and(|deadline| this.port.borrow().now() > deadline)
            {
                let e = ::ridl_rt::error::ClientError::Send(
                    ::ridl_rt::port::SendError::Busy,
                );
                this.done = true;
                this.state.call_error.set(Some(e));
                this.state.error.set(Some(e));
                return ::core::task::Poll::Ready(Err(e));
            }
            if let Some(arg) = this.pending.take() {
                this.port.borrow().wake_on(::ridl_rt::port::Interest::Slot, cx.waker());
                let sent = send_put(&mut *this.port.borrow_mut(), this.iface, &arg);
                match sent {
                    Ok(c) => {
                        this.state.correlation.set(Some(c.0));
                        if let Some(deadline) = this.deadline {
                            this.port.borrow_mut().expire_at(c.0, deadline);
                        }
                    }
                    Err(::ridl_rt::port::SendError::Busy) => this.pending = Some(arg),
                    Err(e) => {
                        this.state
                            .call_error
                            .set(Some(::ridl_rt::error::ClientError::Send(e)));
                        this.state.error.set(this.state.call_error.get());
                    }
                }
            }
            let mut result = this.state.call_error.get().map(Err);
            if let (true, Some(c)) = (result.is_none(), this.state.correlation.get()) {
                this.port
                    .borrow()
                    .wake_on(::ridl_rt::port::Interest::Outcome(c), cx.waker());
                result = poll_put_ack(&mut *this.port.borrow_mut(), PutCorrelation(c))
                    .map(|v| v.map_err(::ridl_rt::error::ClientError::Call));
            }
            if result.is_none() && this.pending.is_some()
                && this
                    .deadline
                    .is_some_and(|deadline| this.port.borrow().now() > deadline)
            {
                result = Some(
                    Err(
                        ::ridl_rt::error::ClientError::Send(
                            ::ridl_rt::port::SendError::Busy,
                        ),
                    ),
                );
            }
            if let Some(result) = result {
                this.done = true;
                this.state.ack.set(true);
                if result.is_err() {
                    this.state.error.set(result.err());
                    this.state.forget(this.port);
                } else if this.state.ended.get() {
                    this.state.forget(this.port);
                }
                ::core::task::Poll::Ready(result)
            } else {
                this.state.call_waker.set(Some(cx.waker().clone()));
                ::core::task::Poll::Pending
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::core::ops::Drop for PutCall<'_, P> {
        fn drop(&mut self) {
            if !self.done {
                self.state
                    .error
                    .set(
                        Some(
                            ::ridl_rt::error::ClientError::Call(
                                ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Interrupted,
                                ),
                            ),
                        ),
                    );
                self.state.forget(self.port);
            }
        }
    }
    ///The command's parameter sink. It shares the call's port without allocating. Empty writes are local no-ops; peer refusal is learned from a push or end. Dropping it before end interrupts the upload and resolves an unresolved acknowledgment with the sink's recorded error, or Transport::Interrupted when no error is recorded.
    pub struct PutSink<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > {
        port: &'a ::core::cell::RefCell<P>,
        state: &'a UploadState,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > PutSink<'_, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        ///The maximum chunk length in bytes.
        pub const LIMIT: usize = 16128;
        ///Offers a chunk up to LIMIT. Empty input returns zero without a port call. Pending input registers the stream wake interest before trying the push.
        pub fn poll_write(
            &mut self,
            cx: &mut ::core::task::Context<'_>,
            input: &[u8],
        ) -> ::core::task::Poll<Result<usize, ::ridl_rt::error::ClientError>> {
            if input.is_empty() {
                return ::core::task::Poll::Ready(Ok(0));
            }
            self.state.sink_waker.take();
            if let Some(e) = self.state.error.get() {
                return ::core::task::Poll::Ready(Err(e));
            }
            if self.state.ended.get() {
                return ::core::task::Poll::Ready(
                    Err(upload_push_error(::ridl_rt::port::PushError::Ended)),
                );
            }
            let Some(c) = self.state.correlation.get() else {
                self.port.borrow().wake_on(::ridl_rt::port::Interest::Slot, cx.waker());
                self.state.sink_waker.set(Some(cx.waker().clone()));
                return ::core::task::Poll::Pending;
            };
            let n = input.len().min(Self::LIMIT);
            self.port
                .borrow()
                .wake_on(
                    ::ridl_rt::port::Interest::Stream(
                        c,
                        ::ridl_rt::contract::StreamNo(1),
                    ),
                    cx.waker(),
                );
            let result = self
                .port
                .borrow_mut()
                .push(c, ::ridl_rt::contract::StreamNo(1), &input[..n]);
            match result {
                Ok(0) => {
                    self.state.sink_waker.set(Some(cx.waker().clone()));
                    ::core::task::Poll::Pending
                }
                Ok(n) => ::core::task::Poll::Ready(Ok(n)),
                Err(e) => {
                    let error = upload_push_error(e);
                    self.state.error.set(Some(error));
                    ::core::task::Poll::Ready(Err(error))
                }
            }
        }
        ///Waits until a prefix of the input is accepted and returns its byte length.
        pub async fn write(
            &mut self,
            input: &[u8],
        ) -> Result<usize, ::ridl_rt::error::ClientError> {
            ::core::future::poll_fn(|cx| self.poll_write(cx, input)).await
        }
        ///Flushes a held element. With no held element readiness describes local capacity and does not probe the peer.
        pub fn poll_ready(
            &mut self,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Result<(), ::ridl_rt::error::ClientError>> {
            self.state.sink_waker.take();
            if let Some(e) = self.state.error.get() {
                return ::core::task::Poll::Ready(Err(e));
            }
            let _ = cx;
            ::core::task::Poll::Ready(Ok(()))
        }
        ///Waits until the sink has no held element.
        pub async fn ready(&mut self) -> Result<(), ::ridl_rt::error::ClientError> {
            ::core::future::poll_fn(|cx| self.poll_ready(cx)).await
        }
        ///Flushes the held element and ends the parameter stream. The call retains ownership until acknowledgment.
        pub fn poll_end(
            &mut self,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Result<(), ::ridl_rt::error::ClientError>> {
            if self.state.ended.get() {
                return ::core::task::Poll::Ready(Ok(()));
            }
            match self.poll_ready(cx) {
                ::core::task::Poll::Ready(Ok(())) => {}
                other => return other,
            }
            let Some(c) = self.state.correlation.get() else {
                self.port.borrow().wake_on(::ridl_rt::port::Interest::Slot, cx.waker());
                self.state.sink_waker.set(Some(cx.waker().clone()));
                return ::core::task::Poll::Pending;
            };
            let result = self
                .port
                .borrow_mut()
                .end(c, ::ridl_rt::contract::StreamNo(1))
                .map_err(upload_push_error);
            if result.is_ok() {
                self.state.ended.set(true);
                if let Some(bound) = self.state.reply_bound.get() {
                    let deadline = ::ridl_rt::sample::Timestamp(
                        self.port.borrow().now().0.saturating_add(bound.0),
                    );
                    self.port.borrow_mut().expire_at(c, deadline);
                }
                if self.state.ack.get() && !self.state.reply_stream.get() {
                    self.state.forget(self.port);
                }
            } else {
                self.state.error.set(result.err());
            }
            ::core::task::Poll::Ready(result)
        }
        ///Ends the stream after flushing any held element.
        pub async fn end(&mut self) -> Result<(), ::ridl_rt::error::ClientError> {
            ::core::future::poll_fn(|cx| self.poll_end(cx)).await
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::core::ops::Drop for PutSink<'_, P> {
        fn drop(&mut self) {
            if !self.state.ended.get() {
                let error = self
                    .state
                    .error
                    .get()
                    .unwrap_or(
                        ::ridl_rt::error::ClientError::Call(
                            ::ridl_rt::error::CallError::Transport(
                                ::ridl_rt::error::Transport::Interrupted,
                            ),
                        ),
                    );
                if let (true, Some(c)) = (
                    self.state.error.get().is_none() && !self.state.forgotten.get(),
                    self.state.correlation.get(),
                ) {
                    let _ = self
                        .port
                        .borrow_mut()
                        .abort(
                            c,
                            ::ridl_rt::contract::StreamNo(1),
                            ::ridl_rt::error::CallError::Transport(
                                ::ridl_rt::error::Transport::Interrupted,
                            ),
                        );
                }
                if self.state.error.get().is_none() {
                    self.state.error.set(Some(error));
                }
                if self.state.call_error.get().is_none() {
                    self.state.call_error.set(Some(error));
                }
                self.state.forget(self.port);
            }
        }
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
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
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
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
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
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum StreamState {
        First(usize),
        Open,
        Refused(::ridl_rt::error::CallError),
        Stopped,
        Done,
    }
    ///The future of query `history`, returned by `Client::history`. It resolves to `HistoryStream`, the reply stream, once its first element or its end arrived; to `ClientError::Send` when the call was not sent, including `SendError::Busy` when no slot was free within the call's bound; and to the outcome the provider settled when it failed the call before any element. Once the call was sent, the future resolves only to what the port returns: it hands the call's deadline to the port with `Caller::expire_at` when it sends, and the port decides when the call is lost and which expired outcome it then returns. A first chunk that is no legal element resolves it to the stream, which yields the refusal, `Transport::Corrupt`, as its one error. Each poll registers its interest, reads the port once, and returns. Dropping the future while it waits calls `Caller::forget` on the call, which interrupts the stream; a future that resolved to an error has already done so, and one that resolved to the stream handed the call to it. Polling it again after it resolved panics.
    #[must_use = "the query was sent, or waits for a slot; its stream is taken only when the future is polled"]
    pub struct HistoryCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: ::core::option::Option<&'a mut P>,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: HistoryPhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum HistoryPhase {
        Unsent(super::Level),
        Waiting(HistoryCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > HistoryCall<'_, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn expired(&self) -> bool {
            match (&self.port, self.deadline) {
                (Some(port), Some(deadline)) => port.now() > deadline,
                _ => false,
            }
        }
        fn port(&mut self) -> &mut P {
            match self.port.as_deref_mut() {
                Some(port) => port,
                None => panic!("`HistoryCall` polled after completion"),
            }
        }
    }
    impl<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for HistoryCall<'a, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<
            HistoryStream<'a, P>,
            ::ridl_rt::error::ClientError,
        >;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, HistoryPhase::Done) {
                    HistoryPhase::Done => panic!("`HistoryCall` polled after completion"),
                    HistoryPhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    HistoryPhase::Unsent(__arg) => {
                        if this.expired() {
                            return ::core::task::Poll::Ready(
                                Err(
                                    ::ridl_rt::error::ClientError::Send(
                                        ::ridl_rt::port::SendError::Busy,
                                    ),
                                ),
                            );
                        }
                        let deadline = this.deadline;
                        let iface = this.iface;
                        let port = this.port();
                        port.wake_on(::ridl_rt::port::Interest::Slot, cx.waker());
                        match send_history(port, iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = deadline {
                                    port.expire_at(correlation.0, deadline);
                                }
                                this.phase = HistoryPhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = HistoryPhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    HistoryPhase::Waiting(correlation) => {
                        let port = this.port();
                        port.wake_on(
                            ::ridl_rt::port::Interest::Stream(
                                correlation.0,
                                ::ridl_rt::port::REPLY_STREAM,
                            ),
                            cx.waker(),
                        );
                        let mut __buf = <super::Reading as ::ridl_rt::payload::Payload<
                            P::Encoding,
                        >>::BUFFER;
                        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
                            &mut __buf,
                        );
                        let state = match port
                            .pull(correlation.0, ::ridl_rt::port::REPLY_STREAM, buf)
                        {
                            Ok(::ridl_rt::port::Pull::Chunk(len)) => {
                                StreamState::First(len)
                            }
                            Ok(::ridl_rt::port::Pull::Pending) => {
                                this.phase = HistoryPhase::Waiting(correlation);
                                return ::core::task::Poll::Pending;
                            }
                            Ok(::ridl_rt::port::Pull::End) => {
                                port.forget(correlation.0);
                                StreamState::Done
                            }
                            Ok(::ridl_rt::port::Pull::Failed(error)) => {
                                port.forget(correlation.0);
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Call(error)),
                                );
                            }
                            Err(::ridl_rt::port::ReadError::Short { .. }) => {
                                let error = ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Corrupt,
                                );
                                let _ = port
                                    .abort(correlation.0, ::ridl_rt::port::REPLY_STREAM, error);
                                StreamState::Refused(error)
                            }
                            Err(error) => {
                                port.forget(correlation.0);
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Read(error)),
                                );
                            }
                        };
                        let port = match this.port.take() {
                            Some(port) => port,
                            None => panic!("`HistoryCall` polled after completion"),
                        };
                        return ::core::task::Poll::Ready(
                            Ok(HistoryStream {
                                port,
                                correlation,
                                buffer: __buf,
                                state,
                            }),
                        );
                    }
                }
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::ops::Drop for HistoryCall<'_, P> {
        fn drop(&mut self) {
            if let (Some(port), HistoryPhase::Waiting(correlation)) = (
                &mut self.port,
                &self.phase,
            ) {
                port.forget(correlation.0);
            }
        }
    }
    ///The reply stream of query `history`, which `HistoryCall` resolves to. `poll_next` is the pull API, the whole face on a target without `std`: it registers the stream's interest, pulls one chunk, and verifies and decodes it as one element; `next` awaits it. An element that fails its check refuses the stream with `Contract::InvalidValue`, and a chunk that is no well-formed element, or longer than any legal one, refuses it with `Transport::Corrupt`: the stream is aborted with that outcome, which the provider reads from its next push, and the refusal is the one error the stream yields; the call is kept until the stream is dropped. A stream the provider stopped yields its outcome, `Transport::Interrupted` for a stop on purpose, as its one error, and the call is forgotten at once, as it is after the end. After the end or an error every later `poll_next` is `Ready(None)`. Dropping the stream forgets the call, once, unless the end or the provider's failure already did; before the end that interrupts the stream (ridl §12).
    #[must_use = "dropping the stream before its end interrupts it"]
    pub struct HistoryStream<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    >
    where
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        port: &'a mut P,
        correlation: HistoryCorrelation,
        buffer: <super::Reading as ::ridl_rt::payload::Payload<P::Encoding>>::Buffer,
        state: StreamState,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > HistoryStream<'_, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        /// Pulls the next element: `Ready(Some(Ok(element)))` with the
        /// next element, `Ready(None)` once the stream ended,
        /// `Ready(Some(Err(error)))` once and then `Ready(None)` when
        /// the stream stopped or was refused, and `Pending` while no
        /// chunk is waiting, after the waker of `cx` was registered
        /// under `Interest::Stream`. A refused stream keeps its call
        /// until this value is dropped.
        pub fn poll_next(
            &mut self,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<
            ::core::option::Option<
                ::core::result::Result<super::Reading, ::ridl_rt::error::ClientError>,
            >,
        > {
            let len = match self.state {
                StreamState::Done | StreamState::Stopped => {
                    return ::core::task::Poll::Ready(None);
                }
                StreamState::Refused(error) => {
                    self.state = StreamState::Stopped;
                    return ::core::task::Poll::Ready(
                        Some(Err(::ridl_rt::error::ClientError::Call(error))),
                    );
                }
                StreamState::First(len) => {
                    self.state = StreamState::Open;
                    len
                }
                StreamState::Open => {
                    self.port
                        .wake_on(
                            ::ridl_rt::port::Interest::Stream(
                                self.correlation.0,
                                ::ridl_rt::port::REPLY_STREAM,
                            ),
                            cx.waker(),
                        );
                    match self
                        .port
                        .pull(
                            self.correlation.0,
                            ::ridl_rt::port::REPLY_STREAM,
                            ::core::convert::AsMut::as_mut(&mut self.buffer),
                        )
                    {
                        Ok(::ridl_rt::port::Pull::Chunk(len)) => len,
                        Ok(::ridl_rt::port::Pull::Pending) => {
                            return ::core::task::Poll::Pending;
                        }
                        Ok(::ridl_rt::port::Pull::End) => {
                            self.finish();
                            return ::core::task::Poll::Ready(None);
                        }
                        Ok(::ridl_rt::port::Pull::Failed(error)) => {
                            self.finish();
                            return ::core::task::Poll::Ready(
                                Some(Err(::ridl_rt::error::ClientError::Call(error))),
                            );
                        }
                        Err(::ridl_rt::port::ReadError::Short { .. }) => {
                            return ::core::task::Poll::Ready(
                                Some(
                                    Err(
                                        self
                                            .refuse(
                                                ::ridl_rt::error::CallError::Transport(
                                                    ::ridl_rt::error::Transport::Corrupt,
                                                ),
                                            ),
                                    ),
                                ),
                            );
                        }
                        Err(error) => {
                            self.finish();
                            return ::core::task::Poll::Ready(
                                Some(Err(::ridl_rt::error::ClientError::Read(error))),
                            );
                        }
                    }
                }
            };
            let buf: &[::core::primitive::u8] = ::core::convert::AsRef::as_ref(
                &self.buffer,
            );
            let element = match ::ridl_rt::payload::Ref::<
                super::Reading,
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
            };
            ::core::task::Poll::Ready(
                Some(
                    match element {
                        Ok(element) => Ok(element),
                        Err(error) => Err(self.refuse(error)),
                    },
                ),
            )
        }
        /// Awaits the next element: `poll_next` as a future.
        pub async fn next(
            &mut self,
        ) -> ::core::option::Option<
            ::core::result::Result<super::Reading, ::ridl_rt::error::ClientError>,
        > {
            ::core::future::poll_fn(|cx| self.poll_next(cx)).await
        }
        fn finish(&mut self) {
            self.state = StreamState::Done;
            self.port.forget(self.correlation.0);
        }
        fn refuse(
            &mut self,
            error: ::ridl_rt::error::CallError,
        ) -> ::ridl_rt::error::ClientError {
            let _ = self
                .port
                .abort(self.correlation.0, ::ridl_rt::port::REPLY_STREAM, error);
            self.state = StreamState::Stopped;
            ::ridl_rt::error::ClientError::Call(error)
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::ops::Drop for HistoryStream<'_, P>
    where
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn drop(&mut self) {
            if self.state != StreamState::Done {
                self.port.forget(self.correlation.0);
            }
        }
    }
    ///The future of query `raw`, resolving to `RawStream` when its first chunk or end arrives. It yields a send error if admission fails. Once the call was sent, it resolves only to what the port returns: the future hands the deadline to the port with `Caller::expire_at`, and the port decides when the call is lost. The first chunk is retained inline. Dropping a waiting future forgets the call and interrupts the stream. A chunk above LIMIT is refused as Corrupt, and the stream yields that error once; text chunks are checked for UTF-8 before the application sees them. Polling a completed future panics.
    #[must_use = "the query was sent, or waits for a slot; its stream is taken only when the future is polled"]
    pub struct RawCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: ::core::option::Option<&'a mut P>,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: RawPhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum RawPhase {
        Unsent(super::Level),
        Waiting(RawCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > RawCall<'_, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn expired(&self) -> bool {
            match (&self.port, self.deadline) {
                (Some(port), Some(deadline)) => port.now() > deadline,
                _ => false,
            }
        }
        fn port(&mut self) -> &mut P {
            match self.port.as_deref_mut() {
                Some(port) => port,
                None => panic!("`RawCall` polled after completion"),
            }
        }
    }
    impl<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for RawCall<'a, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<
            RawStream<'a, P>,
            ::ridl_rt::error::ClientError,
        >;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, RawPhase::Done) {
                    RawPhase::Done => panic!("`RawCall` polled after completion"),
                    RawPhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    RawPhase::Unsent(__arg) => {
                        if this.expired() {
                            return ::core::task::Poll::Ready(
                                Err(
                                    ::ridl_rt::error::ClientError::Send(
                                        ::ridl_rt::port::SendError::Busy,
                                    ),
                                ),
                            );
                        }
                        let deadline = this.deadline;
                        let iface = this.iface;
                        let port = this.port();
                        port.wake_on(::ridl_rt::port::Interest::Slot, cx.waker());
                        match send_raw(port, iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = deadline {
                                    port.expire_at(correlation.0, deadline);
                                }
                                this.phase = RawPhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = RawPhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    RawPhase::Waiting(correlation) => {
                        let port = this.port();
                        port.wake_on(
                            ::ridl_rt::port::Interest::Stream(
                                correlation.0,
                                ::ridl_rt::port::REPLY_STREAM,
                            ),
                            cx.waker(),
                        );
                        let mut __buf = [0u8; 16128];
                        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
                            &mut __buf,
                        );
                        let state = match port
                            .pull(correlation.0, ::ridl_rt::port::REPLY_STREAM, buf)
                        {
                            Ok(::ridl_rt::port::Pull::Chunk(len)) => {
                                StreamState::First(len)
                            }
                            Ok(::ridl_rt::port::Pull::Pending) => {
                                this.phase = RawPhase::Waiting(correlation);
                                return ::core::task::Poll::Pending;
                            }
                            Ok(::ridl_rt::port::Pull::End) => {
                                port.forget(correlation.0);
                                StreamState::Done
                            }
                            Ok(::ridl_rt::port::Pull::Failed(error)) => {
                                port.forget(correlation.0);
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Call(error)),
                                );
                            }
                            Err(::ridl_rt::port::ReadError::Short { .. }) => {
                                let error = ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Corrupt,
                                );
                                let _ = port
                                    .abort(correlation.0, ::ridl_rt::port::REPLY_STREAM, error);
                                StreamState::Refused(error)
                            }
                            Err(error) => {
                                port.forget(correlation.0);
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Read(error)),
                                );
                            }
                        };
                        let port = match this.port.take() {
                            Some(port) => port,
                            None => panic!("`RawCall` polled after completion"),
                        };
                        return ::core::task::Poll::Ready(
                            Ok(RawStream {
                                port,
                                correlation,
                                buffer: __buf,
                                state,
                                offset: 0,
                                end: 0,
                            }),
                        );
                    }
                }
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::ops::Drop for RawCall<'_, P> {
        fn drop(&mut self) {
            if let (Some(port), RawPhase::Waiting(correlation)) = (
                &mut self.port,
                &self.phase,
            ) {
                port.forget(correlation.0);
            }
        }
    }
    /// A streamed reply with one inline staging buffer. Dropping it before
    /// the end forgets the call and interrupts the provider. A locally
    /// refused stream keeps its call until drop, so the next provider push
    /// can read the refusal. After end or a provider failure it is forgotten.
    #[must_use = "dropping a reply stream before its end interrupts it"]
    pub struct RawStream<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        correlation: RawCorrelation,
        buffer: [u8; 16128],
        state: StreamState,
        offset: usize,
        end: usize,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > RawStream<'_, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        /// The maximum number of bytes in one port chunk.
        pub const LIMIT: usize = 16128;
        fn poll_chunk(
            &mut self,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Result<Option<usize>, ::ridl_rt::error::ClientError>> {
            match self.state {
                StreamState::Done | StreamState::Stopped => {
                    return ::core::task::Poll::Ready(Ok(None));
                }
                StreamState::Refused(error) => {
                    self.state = StreamState::Stopped;
                    return ::core::task::Poll::Ready(
                        Err(::ridl_rt::error::ClientError::Call(error)),
                    );
                }
                StreamState::First(len) => {
                    self.state = StreamState::Open;
                    return ::core::task::Poll::Ready(Ok(Some(len)));
                }
                StreamState::Open => {}
            }
            self.port
                .wake_on(
                    ::ridl_rt::port::Interest::Stream(
                        self.correlation.0,
                        ::ridl_rt::port::REPLY_STREAM,
                    ),
                    cx.waker(),
                );
            match self
                .port
                .pull(
                    self.correlation.0,
                    ::ridl_rt::port::REPLY_STREAM,
                    &mut self.buffer,
                )
            {
                Ok(::ridl_rt::port::Pull::Chunk(len)) => {
                    ::core::task::Poll::Ready(Ok(Some(len)))
                }
                Ok(::ridl_rt::port::Pull::Pending) => ::core::task::Poll::Pending,
                Ok(::ridl_rt::port::Pull::End) => {
                    self.finish();
                    ::core::task::Poll::Ready(Ok(None))
                }
                Ok(::ridl_rt::port::Pull::Failed(error)) => {
                    self.finish();
                    ::core::task::Poll::Ready(
                        Err(::ridl_rt::error::ClientError::Call(error)),
                    )
                }
                Err(::ridl_rt::port::ReadError::Short { .. }) => {
                    ::core::task::Poll::Ready(
                        Err(
                            self
                                .refuse(
                                    ::ridl_rt::error::CallError::Transport(
                                        ::ridl_rt::error::Transport::Corrupt,
                                    ),
                                ),
                        ),
                    )
                }
                Err(error) => {
                    self.finish();
                    ::core::task::Poll::Ready(
                        Err(::ridl_rt::error::ClientError::Read(error)),
                    )
                }
            }
        }
        fn finish(&mut self) {
            self.state = StreamState::Done;
            self.port.forget(self.correlation.0);
        }
        fn refuse(
            &mut self,
            error: ::ridl_rt::error::CallError,
        ) -> ::ridl_rt::error::ClientError {
            let _ = self
                .port
                .abort(self.correlation.0, ::ridl_rt::port::REPLY_STREAM, error);
            self.state = StreamState::Stopped;
            ::ridl_rt::error::ClientError::Call(error)
        }
        /// Reads bytes, retaining the rest of a chunk for a short buffer.
        /// An empty buffer returns zero without pulling. With a nonempty
        /// buffer, zero is the end. A failure is yielded once.
        pub fn poll_read(
            &mut self,
            cx: &mut ::core::task::Context<'_>,
            buf: &mut [u8],
        ) -> ::core::task::Poll<Result<usize, ::ridl_rt::error::ClientError>> {
            if buf.is_empty() {
                return ::core::task::Poll::Ready(Ok(0));
            }
            loop {
                if self.offset < self.end {
                    let n = buf.len().min(self.end - self.offset);
                    buf[..n].copy_from_slice(&self.buffer[self.offset..self.offset + n]);
                    self.offset += n;
                    return ::core::task::Poll::Ready(Ok(n));
                }
                match self.poll_chunk(cx) {
                    ::core::task::Poll::Pending => return ::core::task::Poll::Pending,
                    ::core::task::Poll::Ready(Err(error)) => {
                        return ::core::task::Poll::Ready(Err(error));
                    }
                    ::core::task::Poll::Ready(Ok(None)) => {
                        return ::core::task::Poll::Ready(Ok(0));
                    }
                    ::core::task::Poll::Ready(Ok(Some(len))) => {
                        self.offset = 0;
                        self.end = len;
                    }
                }
            }
        }
        /// Awaits a read into the supplied buffer.
        pub async fn read(
            &mut self,
            buf: &mut [u8],
        ) -> Result<usize, ::ridl_rt::error::ClientError> {
            ::core::future::poll_fn(|cx| self.poll_read(cx, buf)).await
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::ops::Drop for RawStream<'_, P> {
        fn drop(&mut self) {
            if self.state != StreamState::Done {
                self.port.forget(self.correlation.0);
            }
        }
    }
    ///The future of query `log`, resolving to `LogStream` when its first chunk or end arrives. It yields a send error if admission fails. Once the call was sent, it resolves only to what the port returns: the future hands the deadline to the port with `Caller::expire_at`, and the port decides when the call is lost. The first chunk is retained inline. Dropping a waiting future forgets the call and interrupts the stream. A chunk above LIMIT is refused as Corrupt, and the stream yields that error once; text chunks are checked for UTF-8 before the application sees them. Polling a completed future panics.
    #[must_use = "the query was sent, or waits for a slot; its stream is taken only when the future is polled"]
    pub struct LogCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: ::core::option::Option<&'a mut P>,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: LogPhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum LogPhase {
        Unsent(super::Level),
        Waiting(LogCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > LogCall<'_, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn expired(&self) -> bool {
            match (&self.port, self.deadline) {
                (Some(port), Some(deadline)) => port.now() > deadline,
                _ => false,
            }
        }
        fn port(&mut self) -> &mut P {
            match self.port.as_deref_mut() {
                Some(port) => port,
                None => panic!("`LogCall` polled after completion"),
            }
        }
    }
    impl<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for LogCall<'a, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<
            LogStream<'a, P>,
            ::ridl_rt::error::ClientError,
        >;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, LogPhase::Done) {
                    LogPhase::Done => panic!("`LogCall` polled after completion"),
                    LogPhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    LogPhase::Unsent(__arg) => {
                        if this.expired() {
                            return ::core::task::Poll::Ready(
                                Err(
                                    ::ridl_rt::error::ClientError::Send(
                                        ::ridl_rt::port::SendError::Busy,
                                    ),
                                ),
                            );
                        }
                        let deadline = this.deadline;
                        let iface = this.iface;
                        let port = this.port();
                        port.wake_on(::ridl_rt::port::Interest::Slot, cx.waker());
                        match send_log(port, iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = deadline {
                                    port.expire_at(correlation.0, deadline);
                                }
                                this.phase = LogPhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = LogPhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    LogPhase::Waiting(correlation) => {
                        let port = this.port();
                        port.wake_on(
                            ::ridl_rt::port::Interest::Stream(
                                correlation.0,
                                ::ridl_rt::port::REPLY_STREAM,
                            ),
                            cx.waker(),
                        );
                        let mut __buf = [0u8; 16128];
                        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
                            &mut __buf,
                        );
                        let state = match port
                            .pull(correlation.0, ::ridl_rt::port::REPLY_STREAM, buf)
                        {
                            Ok(::ridl_rt::port::Pull::Chunk(len)) => {
                                StreamState::First(len)
                            }
                            Ok(::ridl_rt::port::Pull::Pending) => {
                                this.phase = LogPhase::Waiting(correlation);
                                return ::core::task::Poll::Pending;
                            }
                            Ok(::ridl_rt::port::Pull::End) => {
                                port.forget(correlation.0);
                                StreamState::Done
                            }
                            Ok(::ridl_rt::port::Pull::Failed(error)) => {
                                port.forget(correlation.0);
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Call(error)),
                                );
                            }
                            Err(::ridl_rt::port::ReadError::Short { .. }) => {
                                let error = ::ridl_rt::error::CallError::Transport(
                                    ::ridl_rt::error::Transport::Corrupt,
                                );
                                let _ = port
                                    .abort(correlation.0, ::ridl_rt::port::REPLY_STREAM, error);
                                StreamState::Refused(error)
                            }
                            Err(error) => {
                                port.forget(correlation.0);
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Read(error)),
                                );
                            }
                        };
                        let port = match this.port.take() {
                            Some(port) => port,
                            None => panic!("`LogCall` polled after completion"),
                        };
                        return ::core::task::Poll::Ready(
                            Ok(LogStream {
                                port,
                                correlation,
                                buffer: __buf,
                                state,
                            }),
                        );
                    }
                }
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::ops::Drop for LogCall<'_, P> {
        fn drop(&mut self) {
            if let (Some(port), LogPhase::Waiting(correlation)) = (
                &mut self.port,
                &self.phase,
            ) {
                port.forget(correlation.0);
            }
        }
    }
    /// A streamed reply with one inline staging buffer. Dropping it before
    /// the end forgets the call and interrupts the provider. A locally
    /// refused stream keeps its call until drop, so the next provider push
    /// can read the refusal. After end or a provider failure it is forgotten.
    #[must_use = "dropping a reply stream before its end interrupts it"]
    pub struct LogStream<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        correlation: LogCorrelation,
        buffer: [u8; 16128],
        state: StreamState,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > LogStream<'_, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        /// The maximum number of bytes in one port chunk.
        pub const LIMIT: usize = 16128;
        fn poll_chunk(
            &mut self,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Result<Option<usize>, ::ridl_rt::error::ClientError>> {
            match self.state {
                StreamState::Done | StreamState::Stopped => {
                    return ::core::task::Poll::Ready(Ok(None));
                }
                StreamState::Refused(error) => {
                    self.state = StreamState::Stopped;
                    return ::core::task::Poll::Ready(
                        Err(::ridl_rt::error::ClientError::Call(error)),
                    );
                }
                StreamState::First(len) => {
                    self.state = StreamState::Open;
                    return ::core::task::Poll::Ready(Ok(Some(len)));
                }
                StreamState::Open => {}
            }
            self.port
                .wake_on(
                    ::ridl_rt::port::Interest::Stream(
                        self.correlation.0,
                        ::ridl_rt::port::REPLY_STREAM,
                    ),
                    cx.waker(),
                );
            match self
                .port
                .pull(
                    self.correlation.0,
                    ::ridl_rt::port::REPLY_STREAM,
                    &mut self.buffer,
                )
            {
                Ok(::ridl_rt::port::Pull::Chunk(len)) => {
                    ::core::task::Poll::Ready(Ok(Some(len)))
                }
                Ok(::ridl_rt::port::Pull::Pending) => ::core::task::Poll::Pending,
                Ok(::ridl_rt::port::Pull::End) => {
                    self.finish();
                    ::core::task::Poll::Ready(Ok(None))
                }
                Ok(::ridl_rt::port::Pull::Failed(error)) => {
                    self.finish();
                    ::core::task::Poll::Ready(
                        Err(::ridl_rt::error::ClientError::Call(error)),
                    )
                }
                Err(::ridl_rt::port::ReadError::Short { .. }) => {
                    ::core::task::Poll::Ready(
                        Err(
                            self
                                .refuse(
                                    ::ridl_rt::error::CallError::Transport(
                                        ::ridl_rt::error::Transport::Corrupt,
                                    ),
                                ),
                        ),
                    )
                }
                Err(error) => {
                    self.finish();
                    ::core::task::Poll::Ready(
                        Err(::ridl_rt::error::ClientError::Read(error)),
                    )
                }
            }
        }
        fn finish(&mut self) {
            self.state = StreamState::Done;
            self.port.forget(self.correlation.0);
        }
        fn refuse(
            &mut self,
            error: ::ridl_rt::error::CallError,
        ) -> ::ridl_rt::error::ClientError {
            let _ = self
                .port
                .abort(self.correlation.0, ::ridl_rt::port::REPLY_STREAM, error);
            self.state = StreamState::Stopped;
            ::ridl_rt::error::ClientError::Call(error)
        }
        fn poll_text_len(
            &mut self,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Option<Result<usize, ::ridl_rt::error::ClientError>>> {
            loop {
                match self.poll_chunk(cx) {
                    ::core::task::Poll::Pending => return ::core::task::Poll::Pending,
                    ::core::task::Poll::Ready(Ok(None)) => {
                        return ::core::task::Poll::Ready(None);
                    }
                    ::core::task::Poll::Ready(Err(error)) => {
                        return ::core::task::Poll::Ready(Some(Err(error)));
                    }
                    ::core::task::Poll::Ready(Ok(Some(0))) => continue,
                    ::core::task::Poll::Ready(Ok(Some(len))) => {
                        if ::core::str::from_utf8(&self.buffer[..len]).is_err() {
                            let error = ::ridl_rt::error::CallError::Contract(
                                ::ridl_rt::error::Contract::InvalidValue(::ridl_rt::payload::Violation {
                                    type_name: Some("string"),
                                    rule: ::ridl_rt::payload::Rule::Utf8,
                                }),
                            );
                            return ::core::task::Poll::Ready(
                                Some(Err(self.refuse(error))),
                            );
                        }
                        return ::core::task::Poll::Ready(Some(Ok(len)));
                    }
                }
            }
        }
        /// Pulls one complete UTF-8 chunk, borrowed until the next call.
        /// Empty chunks are skipped. Invalid UTF-8 aborts the stream
        /// and yields one error, then None.
        pub fn poll_next(
            &mut self,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Option<Result<&str, ::ridl_rt::error::ClientError>>> {
            self.poll_text_len(cx)
                .map(|item| {
                    item
                        .map(|result| {
                            result
                                .map(|len| {
                                    ::core::str::from_utf8(&self.buffer[..len])
                                        .expect("the text chunk was checked")
                                })
                        })
                })
        }
        /// Awaits the next complete text chunk.
        pub async fn next(
            &mut self,
        ) -> Option<Result<&str, ::ridl_rt::error::ClientError>> {
            let item = ::core::future::poll_fn(|cx| self.poll_text_len(cx)).await;
            item.map(|result| {
                result
                    .map(|len| {
                        ::core::str::from_utf8(&self.buffer[..len])
                            .expect("the text chunk was checked")
                    })
            })
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::ops::Drop for LogStream<'_, P> {
        fn drop(&mut self) {
            if self.state != StreamState::Done {
                self.port.forget(self.correlation.0);
            }
        }
    }
    pub(crate) fn send_put<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        args: &super::WidgetPutParams,
    ) -> ::core::result::Result<PutCorrelation, ::ridl_rt::port::SendError>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = args;
        <super::WidgetPut as ::ridl_rt::contract::Command>::require(__arg)
            .map_err(|()| {
                ::ridl_rt::port::SendError::Contract(
                    ::ridl_rt::error::Contract::PreconditionFailed,
                )
            })?;
        let mut __buf = <super::WidgetPutParams as ::ridl_rt::payload::Payload<
            P::Encoding,
        >>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let bytes = match ::ridl_rt::payload::Ref::<
            super::WidgetPutParams,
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
                    "encoding `WidgetPutParams` needs {} bytes and the argument buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                    needed, available
                )
            }
            Err(_) => unreachable!("encoding `WidgetPutParams` failed"),
        };
        __port
            .command(
                __iface,
                ::ridl_rt::contract::Ordinal(4u32),
                bytes,
                ::core::option::Option::None,
            )
            .map(PutCorrelation)
    }
    pub(crate) fn poll_put_ack<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        port: &mut P,
        correlation: PutCorrelation,
    ) -> ::core::option::Option<::core::result::Result<(), ::ridl_rt::error::CallError>>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        port.ack(correlation.0)
    }
    pub(crate) fn send_set_level<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        level: &super::Level,
    ) -> ::core::result::Result<SetLevelCorrelation, ::ridl_rt::port::SendError>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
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
                ::ridl_rt::contract::Ordinal(5u32),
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
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        port.ack(correlation.0)
    }
    pub(crate) fn send_history<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        count: &super::Level,
    ) -> ::core::result::Result<HistoryCorrelation, ::ridl_rt::port::SendError>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = count;
        <super::WidgetHistory as ::ridl_rt::contract::Query>::require(__arg)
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
                ::ridl_rt::contract::Ordinal(1u32),
                bytes,
                ::core::option::Option::None,
            )
            .map(HistoryCorrelation)
    }
    pub(crate) fn send_raw<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        count: &super::Level,
    ) -> ::core::result::Result<RawCorrelation, ::ridl_rt::port::SendError>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = count;
        <super::WidgetRaw as ::ridl_rt::contract::Query>::require(__arg)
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
            .map(RawCorrelation)
    }
    pub(crate) fn send_log<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        count: &super::Level,
    ) -> ::core::result::Result<LogCorrelation, ::ridl_rt::port::SendError>
    where
        super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = count;
        <super::WidgetLog as ::ridl_rt::contract::Query>::require(__arg)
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
                ::ridl_rt::contract::Ordinal(3u32),
                bytes,
                ::core::option::Option::None,
            )
            .map(LogCorrelation)
    }
    /// What an application implements to serve interface `Widget`'s calls.
    ///
    /// An argument is taken by reference because `serve` reads it again when it evaluates a query's `ensure` clauses.
    pub trait Provider {
        ///The consumer of this command's parameter stream.
        type Put: ::ridl_rt::face::ByteConsumer;
        /// Stores bytes.
        ///
        ///Returns the consumer driven by serve after argument validation and successful delivery acknowledgment. Stream failures are reported to the consumer and the producer without changing that acknowledgment.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `data`
        fn put(&mut self, args: &super::WidgetPutParams) -> Self::Put;
        /// Sets the level.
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
        ///The source of query `history`'s reply stream, which `serve` polls for each `Reading` it sends.
        type History: ::ridl_rt::face::Source<Item = super::Reading>;
        /// Reads the last `count` levels.
        ///
        ///Serves query `history`, whose reply is a stream of `Reading`: it returns the source `serve` drives. `serve` polls the source at most once per poll of its own, and only while the stream's window has room; it checks each element against its type before it is sent and ends the stream with `Contract::InvalidValue` on the first one that fails, sends `Ready(None)` as the end of the stream, and an `Interrupted` as `Transport::Interrupted`. The source is dropped once the stream ended, failed, or the caller stopped reading it. `ensure` clauses are not evaluated on a streamed reply.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `count`
        ///   - range 0 ..= 100
        fn history(&mut self, count: &super::Level) -> Self::History;
        ///The byte source of query `raw`'s reply stream.
        type Raw: ::ridl_rt::face::ByteSource;
        /// Reads `count` bytes.
        ///
        ///Returns the byte source `serve` drives. It fills chunks up to the stream's LIMIT and sends a partial chunk when the source is pending or ends. Text is checked for UTF-8 and chunk boundaries preserve complete code points. A source interruption stops the stream with Transport::Interrupted.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `count`
        ///   - range 0 ..= 100
        fn raw(&mut self, count: &super::Level) -> Self::Raw;
        ///The byte source of query `log`'s reply stream.
        type Log: ::ridl_rt::face::ByteSource;
        /// Reads `count` lines.
        ///
        ///Returns the byte source `serve` drives. It fills chunks up to the stream's LIMIT and sends a partial chunk when the source is pending or ends. Text is checked for UTF-8 and chunk boundaries preserve complete code points. A source interruption stops the stream with Transport::Interrupted.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `count`
        ///   - range 0 ..= 100
        fn log(&mut self, count: &super::Level) -> Self::Log;
    }
    impl<H, P> Streams<H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::StreamHandler,
        P: Provider,
        super::Widget: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        pub(crate) fn claim(
            &mut self,
            h: &mut H,
            p: &mut P,
            claim: &::ridl_rt::port::Claim,
            buf: &mut [u8],
        ) -> ::core::result::Result<(), ::ridl_rt::port::SettleError> {
            let streams = self;
            match claim.ord {
                ::ridl_rt::contract::Ordinal(4u32) => {
                    match match ::ridl_rt::payload::Ref::<
                        super::WidgetPutParams,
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
                    } {
                        Err(e) => h.settle(claim.id, Err(e)),
                        Ok(__arg) => {
                            match <super::WidgetPut as ::ridl_rt::contract::Command>::require(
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
                                    if streams.put.is_some() {
                                        h.settle(
                                            claim.id,
                                            Err(
                                                ::ridl_rt::error::CallError::Transport(
                                                    ::ridl_rt::error::Transport::Busy,
                                                ),
                                            ),
                                        )
                                    } else {
                                        let accepted = h.settle(claim.id, Ok(&[]));
                                        if accepted.is_ok() {
                                            streams.put = Some(ByteInputSlot {
                                                claim: claim.id,
                                                consumer: p.put(&__arg),
                                                buffer: [0u8; 16128],
                                                held: None,
                                            });
                                            streams.__started = true;
                                        }
                                        accepted
                                    }
                                }
                            }
                        }
                    }
                }
                ::ridl_rt::contract::Ordinal(5u32) => {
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
                                    p.set_level(&__arg);
                                    accepted
                                }
                            }
                        }
                    }
                }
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
                            match <super::WidgetHistory as ::ridl_rt::contract::Query>::require(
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
                                    if streams.history.is_some() {
                                        h.settle(
                                            claim.id,
                                            Err(
                                                ::ridl_rt::error::CallError::Transport(
                                                    ::ridl_rt::error::Transport::Busy,
                                                ),
                                            ),
                                        )
                                    } else {
                                        streams.history = Some(StreamSlot {
                                            claim: claim.id,
                                            source: p.history(&__arg),
                                            buffer: <super::Reading as ::ridl_rt::payload::Payload<
                                                H::Encoding,
                                            >>::BUFFER,
                                            held: None,
                                        });
                                        streams.__started = true;
                                        Ok(())
                                    }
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
                            match <super::WidgetRaw as ::ridl_rt::contract::Query>::require(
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
                                    if streams.raw.is_some() {
                                        h.settle(
                                            claim.id,
                                            Err(
                                                ::ridl_rt::error::CallError::Transport(
                                                    ::ridl_rt::error::Transport::Busy,
                                                ),
                                            ),
                                        )
                                    } else {
                                        streams.raw = Some(ByteStreamSlot {
                                            claim: claim.id,
                                            source: p.raw(&__arg),
                                            buffer: [0u8; 16128],
                                            held: None,
                                            len: 0,
                                            terminal: None,
                                        });
                                        streams.__started = true;
                                        Ok(())
                                    }
                                }
                            }
                        }
                    }
                }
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
                            match <super::WidgetLog as ::ridl_rt::contract::Query>::require(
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
                                    if streams.log.is_some() {
                                        h.settle(
                                            claim.id,
                                            Err(
                                                ::ridl_rt::error::CallError::Transport(
                                                    ::ridl_rt::error::Transport::Busy,
                                                ),
                                            ),
                                        )
                                    } else {
                                        streams.log = Some(ByteStreamSlot {
                                            claim: claim.id,
                                            source: p.log(&__arg),
                                            buffer: [0u8; 16128],
                                            held: None,
                                            len: 0,
                                            terminal: None,
                                        });
                                        streams.__started = true;
                                        Ok(())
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
    pub(crate) fn dispatch<H, P>(
        h: &mut H,
        p: &mut P,
        buf: &mut [u8],
        budget: &mut usize,
        streams: &mut Streams<H, P>,
    ) -> ::core::result::Result<usize, ::ridl_rt::port::ReadError>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::StreamHandler,
        P: Provider,
        super::Widget: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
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
                        streams.claim(h, p, &claim, buf)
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
    struct ByteInputSlot<C, B> {
        claim: ::ridl_rt::port::ClaimId,
        consumer: C,
        buffer: B,
        held: Option<(usize, usize)>,
    }
    fn drive_input_put<H, P>(
        h: &mut H,
        slot: &mut Option<ByteInputSlot<P::Put, [u8; 16128]>>,
        cx: &mut ::core::task::Context<'_>,
        budget: &mut usize,
    ) -> bool
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamHandler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    {
        let Some(mut stream) = slot.take() else {
            return false;
        };
        let mut forgotten = h.claim_forget(stream.claim);
        if forgotten == ::ridl_rt::port::ClaimForget::NotForgotten {
            h.wake_on_claim_forget(stream.claim, cx.waker());
            forgotten = h.claim_forget(stream.claim);
        }
        if forgotten == ::ridl_rt::port::ClaimForget::Forgotten {
            let e = ::ridl_rt::error::CallError::Transport(
                ::ridl_rt::error::Transport::Interrupted,
            );
            let _ = h.abort_claim(stream.claim, ::ridl_rt::contract::StreamNo(1), e);
            ::ridl_rt::face::ByteConsumer::failed(&mut stream.consumer, e);
            return false;
        }
        if *budget == 0 {
            *slot = Some(stream);
            return true;
        }
        *budget -= 1;
        if let Some((start, end)) = stream.held {
            if start != end {
                match ::ridl_rt::face::ByteConsumer::poll_write(
                    &mut stream.consumer,
                    cx,
                    &stream.buffer[start..end],
                ) {
                    ::core::task::Poll::Pending => {
                        *slot = Some(stream);
                        return false;
                    }
                    ::core::task::Poll::Ready(n) => {
                        assert!(
                            n > 0 && n <= end - start,
                            "ByteConsumer returned invalid length"
                        );
                        stream.held = if start + n == end {
                            None
                        } else {
                            Some((start + n, end))
                        };
                        *slot = Some(stream);
                        return true;
                    }
                }
            }
            stream.held = None;
        }
        h.wake_on(
            ::ridl_rt::port::Interest::ClaimStream(
                stream.claim,
                ::ridl_rt::contract::StreamNo(1),
            ),
            cx.waker(),
        );
        match h
            .pull_claim(
                stream.claim,
                ::ridl_rt::contract::StreamNo(1),
                ::core::convert::AsMut::as_mut(&mut stream.buffer),
            )
        {
            Ok(::ridl_rt::port::Pull::Chunk(n)) => {
                stream.held = Some((0, n));
                *slot = Some(stream);
                true
            }
            Ok(::ridl_rt::port::Pull::End) => {
                ::ridl_rt::face::ByteConsumer::end(&mut stream.consumer);
                false
            }
            Ok(::ridl_rt::port::Pull::Failed(e)) => {
                ::ridl_rt::face::ByteConsumer::failed(&mut stream.consumer, e);
                false
            }
            Ok(::ridl_rt::port::Pull::Pending) => {
                *slot = Some(stream);
                false
            }
            Err(_) => {
                let e = ::ridl_rt::error::CallError::Transport(
                    ::ridl_rt::error::Transport::Corrupt,
                );
                let _ = h.abort_claim(stream.claim, ::ridl_rt::contract::StreamNo(1), e);
                ::ridl_rt::face::ByteConsumer::failed(&mut stream.consumer, e);
                false
            }
        }
    }
    type ElementBuffer<H, T> = <T as ::ridl_rt::payload::Payload<
        <H as ::ridl_rt::port::Encoded>::Encoding,
    >>::Buffer;
    struct StreamSlot<S, B> {
        claim: ::ridl_rt::port::ClaimId,
        source: S,
        buffer: B,
        held: ::core::option::Option<(usize, usize)>,
    }
    struct ByteStreamSlot<S, const N: usize> {
        claim: ::ridl_rt::port::ClaimId,
        source: S,
        buffer: [u8; N],
        len: usize,
        held: Option<usize>,
        terminal: Option<Result<(), ::ridl_rt::error::CallError>>,
    }
    fn drive_bytes<H, S, const N: usize, const TEXT: bool>(
        h: &mut H,
        slot: &mut Option<ByteStreamSlot<S, N>>,
        cx: &mut ::core::task::Context<'_>,
        budget: &mut usize,
    ) -> bool
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamHandler
            + ::ridl_rt::port::Wakeable,
        S: ::ridl_rt::face::ByteSource,
    {
        let Some(stream) = slot.as_mut() else {
            return false;
        };
        let claim = stream.claim;
        let interest = ::ridl_rt::port::Interest::ClaimStream(
            claim,
            ::ridl_rt::port::REPLY_STREAM,
        );
        let mut pending = false;
        let mut polled = false;
        loop {
            if let Some(end) = stream.held {
                h.wake_on(interest, cx.waker());
                match h
                    .push_claim(
                        claim,
                        ::ridl_rt::port::REPLY_STREAM,
                        &stream.buffer[..end],
                    )
                {
                    Ok(taken) if taken == end => {
                        stream.buffer.copy_within(end..stream.len, 0);
                        stream.len -= end;
                        stream.held = None;
                    }
                    Ok(_) => return false,
                    Err(error) => {
                        stop_stream(h, claim, error);
                        *slot = None;
                        return false;
                    }
                }
                if pending {
                    return false;
                }
            }
            if let (0, Some(terminal)) = (stream.len, stream.terminal) {
                match terminal {
                    Ok(()) => {
                        let _ = h.end_claim(claim, ::ridl_rt::port::REPLY_STREAM);
                    }
                    Err(error) => {
                        let _ = h
                            .abort_claim(claim, ::ridl_rt::port::REPLY_STREAM, error);
                    }
                }
                *slot = None;
                return false;
            }
            if stream.len == N || pending || stream.terminal.is_some() {
                let mut end = stream.len;
                let text_error = if TEXT {
                    ::core::str::from_utf8(&stream.buffer[..stream.len]).err()
                } else {
                    None
                };
                if let Some(error) = text_error {
                    end = error.valid_up_to();
                    if error.error_len().is_some() || stream.terminal.is_some() {
                        stream.terminal = Some(
                            Err(
                                ::ridl_rt::error::CallError::Contract(
                                    ::ridl_rt::error::Contract::InvalidValue(::ridl_rt::payload::Violation {
                                        type_name: Some("string"),
                                        rule: ::ridl_rt::payload::Rule::Utf8,
                                    }),
                                ),
                            ),
                        );
                        stream.len = end;
                    }
                }
                if end != 0 {
                    stream.held = Some(end);
                    continue;
                }
                if stream.terminal.is_some() {
                    continue;
                }
                if pending {
                    return false;
                }
            }
            if polled || *budget == 0 {
                return true;
            }
            *budget -= 1;
            polled = true;
            match stream.source.poll_read(cx, &mut stream.buffer[stream.len..]) {
                ::core::task::Poll::Pending => pending = true,
                ::core::task::Poll::Ready(Ok(0)) => stream.terminal = Some(Ok(())),
                ::core::task::Poll::Ready(Ok(n)) => stream.len += n,
                ::core::task::Poll::Ready(Err(::ridl_rt::face::Interrupted)) => {
                    let _ = h
                        .abort_claim(
                            claim,
                            ::ridl_rt::port::REPLY_STREAM,
                            ::ridl_rt::error::CallError::Transport(
                                ::ridl_rt::error::Transport::Interrupted,
                            ),
                        );
                    *slot = None;
                    return false;
                }
            }
        }
    }
    pub(crate) mod __ridl_streams {
        use super::*;
        pub struct Streams<H, P>
        where
            H: ::ridl_rt::port::Encoded,
            P: Provider,
            super::super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
        {
            pub(super) __started: bool,
            pub(super) __port: ::core::marker::PhantomData<H>,
            pub(super) history: ::core::option::Option<
                StreamSlot<P::History, ElementBuffer<H, super::super::Reading>>,
            >,
            pub(super) raw: Option<ByteStreamSlot<P::Raw, 16128>>,
            pub(super) log: Option<ByteStreamSlot<P::Log, 16128>>,
            pub(super) put: Option<ByteInputSlot<P::Put, [u8; 16128]>>,
        }
    }
    use __ridl_streams::Streams;
    fn drive_stream<H, T, S>(
        h: &mut H,
        slot: &mut ::core::option::Option<StreamSlot<S, ElementBuffer<H, T>>>,
        cx: &mut ::core::task::Context<'_>,
        budget: &mut usize,
    ) -> bool
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamHandler
            + ::ridl_rt::port::Wakeable,
        T: ::ridl_rt::payload::Payload<H::Encoding>,
        S: ::ridl_rt::face::Source<Item = T>,
    {
        let Some(stream) = slot.as_mut() else {
            return false;
        };
        let claim = stream.claim;
        let interest = ::ridl_rt::port::Interest::ClaimStream(
            claim,
            ::ridl_rt::port::REPLY_STREAM,
        );
        if let Some((start, end)) = stream.held {
            h.wake_on(interest, cx.waker());
            let bytes = &::core::convert::AsRef::<
                [u8],
            >::as_ref(&stream.buffer)[start..end];
            match h.push_claim(claim, ::ridl_rt::port::REPLY_STREAM, bytes) {
                Ok(taken) if taken == bytes.len() => stream.held = None,
                Ok(_) => return false,
                Err(error) => {
                    stop_stream(h, claim, error);
                    *slot = None;
                    return false;
                }
            }
        }
        if *budget == 0 {
            return true;
        }
        *budget -= 1;
        let element = match stream.source.poll_next(cx) {
            ::core::task::Poll::Pending => return false,
            ::core::task::Poll::Ready(None) => {
                let _ = h.end_claim(claim, ::ridl_rt::port::REPLY_STREAM);
                *slot = None;
                return false;
            }
            ::core::task::Poll::Ready(Some(Err(::ridl_rt::face::Interrupted))) => {
                let _ = h
                    .abort_claim(
                        claim,
                        ::ridl_rt::port::REPLY_STREAM,
                        ::ridl_rt::error::CallError::Transport(
                            ::ridl_rt::error::Transport::Interrupted,
                        ),
                    );
                *slot = None;
                return false;
            }
            ::core::task::Poll::Ready(Some(Ok(element))) => element,
        };
        let buf: &mut [u8] = ::core::convert::AsMut::as_mut(&mut stream.buffer);
        let base = buf.as_ptr() as usize;
        let checked = match ::ridl_rt::payload::Ref::<
            T,
            H::Encoding,
        >::encode(&element, buf) {
            Ok(encoded) => {
                let bytes = encoded.bytes();
                match ::ridl_rt::payload::Ref::<T, H::Encoding>::verify(bytes) {
                    Ok(_) => {
                        let start = bytes.as_ptr() as usize - base;
                        Ok((start, start + bytes.len()))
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
                }
            }
            Err(::ridl_rt::payload::EncodeError::Contract(violation)) => {
                Err(
                    ::ridl_rt::error::CallError::Contract(
                        ::ridl_rt::error::Contract::InvalidValue(violation),
                    ),
                )
            }
            Err(::ridl_rt::payload::EncodeError::Capacity { needed, available }) => {
                unreachable!(
                    "encoding a stream element needs {} bytes and its buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                    needed, available
                )
            }
            Err(_) => unreachable!("encoding a stream element failed"),
        };
        let (start, end) = match checked {
            Ok(range) => range,
            Err(error) => {
                let _ = h.abort_claim(claim, ::ridl_rt::port::REPLY_STREAM, error);
                *slot = None;
                return false;
            }
        };
        h.wake_on(interest, cx.waker());
        let bytes = &::core::convert::AsRef::<[u8]>::as_ref(&stream.buffer)[start..end];
        match h.push_claim(claim, ::ridl_rt::port::REPLY_STREAM, bytes) {
            Ok(taken) if taken == bytes.len() => true,
            Ok(_) => {
                stream.held = Some((start, end));
                false
            }
            Err(error) => {
                stop_stream(h, claim, error);
                *slot = None;
                false
            }
        }
    }
    fn stop_stream<H: ::ridl_rt::port::StreamHandler>(
        h: &mut H,
        claim: ::ridl_rt::port::ClaimId,
        error: ::ridl_rt::port::PushError,
    ) {
        match error {
            ::ridl_rt::port::PushError::Failed(_) => {
                let _ = h.end_claim(claim, ::ridl_rt::port::REPLY_STREAM);
            }
            ::ridl_rt::port::PushError::TooLarge { .. } => {
                let _ = h
                    .abort_claim(
                        claim,
                        ::ridl_rt::port::REPLY_STREAM,
                        ::ridl_rt::error::CallError::Transport(
                            ::ridl_rt::error::Transport::Interrupted,
                        ),
                    );
            }
            _ => {}
        }
    }
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > Streams<H, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        pub(crate) fn new() -> Self {
            Streams {
                __started: false,
                __port: ::core::marker::PhantomData,
                history: None,
                raw: None,
                log: None,
                put: None,
            }
        }
        pub(crate) fn take_started(&mut self) -> bool {
            ::core::mem::take(&mut self.__started)
        }
        pub(crate) fn stop(&mut self, h: &mut H) {
            if let Some(stream) = self.history.take() {
                let _ = h
                    .abort_claim(
                        stream.claim,
                        ::ridl_rt::port::REPLY_STREAM,
                        ::ridl_rt::error::CallError::Transport(
                            ::ridl_rt::error::Transport::Interrupted,
                        ),
                    );
            }
            if let Some(stream) = self.raw.take() {
                let _ = h
                    .abort_claim(
                        stream.claim,
                        ::ridl_rt::port::REPLY_STREAM,
                        ::ridl_rt::error::CallError::Transport(
                            ::ridl_rt::error::Transport::Interrupted,
                        ),
                    );
            }
            if let Some(stream) = self.log.take() {
                let _ = h
                    .abort_claim(
                        stream.claim,
                        ::ridl_rt::port::REPLY_STREAM,
                        ::ridl_rt::error::CallError::Transport(
                            ::ridl_rt::error::Transport::Interrupted,
                        ),
                    );
            }
            if let Some(mut stream) = self.put.take() {
                let _ = h
                    .abort_claim(
                        stream.claim,
                        ::ridl_rt::contract::StreamNo(1),
                        ::ridl_rt::error::CallError::Transport(
                            ::ridl_rt::error::Transport::Interrupted,
                        ),
                    );
                ::ridl_rt::face::ByteConsumer::failed(
                    &mut stream.consumer,
                    ::ridl_rt::error::CallError::Transport(
                        ::ridl_rt::error::Transport::Interrupted,
                    ),
                );
            }
        }
    }
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > Streams<H, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        pub(crate) fn drive(
            &mut self,
            h: &mut H,
            _p: &mut P,
            cx: &mut ::core::task::Context<'_>,
            budget: &mut usize,
        ) -> bool {
            let mut again = false;
            if let Some(stream) = self.history.as_ref() {
                let claim = stream.claim;
                h.wake_on_claim_forget(claim, cx.waker());
                if h.claim_forget(claim) != ::ridl_rt::port::ClaimForget::NotForgotten {
                    stop_stream(
                        h,
                        claim,
                        ::ridl_rt::port::PushError::Failed(
                            ::ridl_rt::error::CallError::Transport(
                                ::ridl_rt::error::Transport::Interrupted,
                            ),
                        ),
                    );
                    self.history = None;
                }
            }
            again
                |= drive_stream::<
                    H,
                    super::Reading,
                    P::History,
                >(h, &mut self.history, cx, budget);
            if let Some(stream) = self.raw.as_ref() {
                let claim = stream.claim;
                h.wake_on_claim_forget(claim, cx.waker());
                if h.claim_forget(claim) != ::ridl_rt::port::ClaimForget::NotForgotten {
                    stop_stream(
                        h,
                        claim,
                        ::ridl_rt::port::PushError::Failed(
                            ::ridl_rt::error::CallError::Transport(
                                ::ridl_rt::error::Transport::Interrupted,
                            ),
                        ),
                    );
                    self.raw = None;
                }
            }
            again
                |= drive_bytes::<H, P::Raw, 16128, false>(h, &mut self.raw, cx, budget);
            if let Some(stream) = self.log.as_ref() {
                let claim = stream.claim;
                h.wake_on_claim_forget(claim, cx.waker());
                if h.claim_forget(claim) != ::ridl_rt::port::ClaimForget::NotForgotten {
                    stop_stream(
                        h,
                        claim,
                        ::ridl_rt::port::PushError::Failed(
                            ::ridl_rt::error::CallError::Transport(
                                ::ridl_rt::error::Transport::Interrupted,
                            ),
                        ),
                    );
                    self.log = None;
                }
            }
            again |= drive_bytes::<H, P::Log, 16128, true>(h, &mut self.log, cx, budget);
            again |= drive_input_put::<H, P>(h, &mut self.put, cx, budget);
            again
        }
    }
    /// Serves interface `Widget`'s commands and queries with `p`, over the handler port `h`, and returns the future that does the serving. `Handler::serve` is called with the interface's command and query ordinals when this function runs; a refusal is a future that is ready with `ProviderError::Serve`. Each poll of the future registers its interest in the interface's claims, then takes and settles the claims the handler has, at most 32 in one poll, so that one poll does not hold a single-threaded executor while callers keep sending. A poll that took 32 claims wakes the future's waker and is `Pending`, so the executor polls it again after other tasks have run; a poll that found no claim left before 32 is `Pending` without waking it. Under `ridl_rt::task::noop_waker` that wake is discarded, so a frame loop that polls the future once per frame settles at most 32 claims per frame; a frame loop that polls with `ridl_rt::task::flag_waker` polls again while its flag was set, up to the loop's own limit of polls per frame. The future resolves only when the handler port fails, to `ProviderError::Claim`; every claim settled before the failure stays settled. `h` is held by value and `p` by `&mut` until the future is dropped.
    ///
    /// # Panics
    ///
    /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before `Handler::serve` is called. A program that must not panic makes the same comparison first, `h.catalog() == <Widget as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Widget` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
    ///
    /// # Streamed replies
    ///
    /// Each query with a streamed reply and no upload returns its reply source after the arguments and require clauses pass. Each serve poll first drives running streams, then takes claims, sharing a budget of 32. A source is polled at most once for each running call and spends one budget unit. A chunk held while the port window is full is retried before another source poll.
    ///
    /// A named-element source uses Source::poll_next: each element is encoded and checked in an inline Payload buffer before transmission. Ready(None) ends it; Ready(Some(Err(Interrupted))) interrupts it. A byte or text source uses ByteSource::poll_read and fills an inline byte buffer without element encoding: Ready(Ok(0)) ends it and Ready(Err(Interrupted)) interrupts it. A partial buffer is pushed when the source is pending or ends. Text chunks preserve complete code points; invalid text or an incomplete code point at normal end is refused with Contract::InvalidValue and Rule::Utf8, after the valid prefix.
    ///
    /// An end settles the reply claim successfully; an interruption stops it with Transport::Interrupted. PushError::TooLarge stops it with Transport::Interrupted, and PushError::Failed ends the claim with the caller's outcome. The source is dropped when its stream ends or stops. One stream runs per member; a concurrent call is settled Transport::Busy. Before driving a source, serve registers for the caller's forget and queries the claim. A reported forget drops the source without polling it and frees the member. On a runtime using the provided defaults, the next failed push detects the forget. Ready progress wakes serve for another poll; a pending source registers its own waker. Dropping serve interrupts every running stream and drops its source.
    ///
    /// # Parameter streams
    ///
    /// Commands and queries with one parameter stream return a Consumer for named elements or a ByteConsumer for bytes and text. Commands acknowledge delivery before driving the consumer. A plain query reply is computed after the upload ends; a duplex query drives the consumer and its named-element reply Source concurrently. Each member has one active slot. Checked elements wait for readiness; a held element or byte suffix is offered before another pull. With nothing held, end and failure are delivered immediately, regardless of readiness. Terminal notifications occur once. Dropping serve interrupts unfinished uploads. Before driving an upload, serve queries the caller's forget. A query registers before querying; a command queries first, then registers and queries again only on NotForgotten. A forgotten query or abandoned command drops its consumer without polling it. A command forgotten after its parameter stream ended normally keeps consuming the queued chunks through End. ByteConsumer::poll_write must accept between one byte and the offered length for nonempty input; violating this contract panics.
    #[track_caller]
    pub fn serve<H, P>(mut h: H, p: &mut P) -> Serve<'_, H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
        super::Widget: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        check_catalog(::ridl_rt::port::Attached::catalog(&h));
        let state = match h
            .serve(
                <super::Widget as ::ridl_rt::contract::Interface>::NUMBER,
                &[
                    ::ridl_rt::contract::Ordinal(4u32),
                    ::ridl_rt::contract::Ordinal(5u32),
                    ::ridl_rt::contract::Ordinal(1u32),
                    ::ridl_rt::contract::Ordinal(2u32),
                    ::ridl_rt::contract::Ordinal(3u32),
                ],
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
            streams: Streams::new(),
        }
    }
    ///The future `serve` returns over interface `Widget`. It holds the handler, the provider, and the claim buffer of `<Widget as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the encoding the handler port carries. It never resolves to `Ok`, and polling it again after it resolved panics.
    #[must_use = "claims are served only while the future is polled"]
    pub struct Serve<
        'a,
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    >
    where
        super::Widget: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        handler: H,
        provider: &'a mut P,
        buf: <super::Widget as ::ridl_rt::contract::Sizes<H::Encoding>>::ClaimBuffer,
        state: ServeState,
        streams: Streams<H, P>,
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
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > ::core::marker::Unpin for Serve<'_, H, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {}
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > ::core::future::Future for Serve<'_, H, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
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
                    let again = this
                        .streams
                        .drive(&mut this.handler, &mut *this.provider, cx, &mut budget);
                    match dispatch(
                        &mut this.handler,
                        &mut *this.provider,
                        ::core::convert::AsMut::as_mut(&mut this.buf),
                        &mut budget,
                        &mut this.streams,
                    ) {
                        Ok(_) => {
                            if this.streams.take_started() || budget == 0 || again {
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
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > ::core::ops::Drop for Serve<'_, H, P>
    where
        super::Widget: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        fn drop(&mut self) {
            self.streams.stop(&mut self.handler);
        }
    }
    pub(crate) mod __ridl_face {
        pub trait __RidlFace<E: ::ridl_rt::encoding::Encoding> {
            type Streams<H, P>
            where
                H: ::ridl_rt::port::Encoded<Encoding = E> + ::ridl_rt::port::Handler
                    + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
                P: super::Provider;
            #[allow(dead_code)]
            fn streams_new<H, P>() -> Self::Streams<H, P>
            where
                H: ::ridl_rt::port::Encoded<Encoding = E> + ::ridl_rt::port::Handler
                    + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
                P: super::Provider;
            #[allow(dead_code)]
            fn streams_claim<H, P>(
                streams: &mut Self::Streams<H, P>,
                h: &mut H,
                p: &mut P,
                claim: &::ridl_rt::port::Claim,
                buf: &mut [u8],
            ) -> ::core::result::Result<(), ::ridl_rt::port::SettleError>
            where
                H: ::ridl_rt::port::Encoded<Encoding = E> + ::ridl_rt::port::Handler
                    + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
                P: super::Provider;
            #[allow(dead_code)]
            fn streams_drive<H, P>(
                streams: &mut Self::Streams<H, P>,
                h: &mut H,
                p: &mut P,
                cx: &mut ::core::task::Context<'_>,
                budget: &mut usize,
            ) -> bool
            where
                H: ::ridl_rt::port::Encoded<Encoding = E> + ::ridl_rt::port::Handler
                    + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
                P: super::Provider;
            #[allow(dead_code)]
            fn streams_take_started<H, P>(streams: &mut Self::Streams<H, P>) -> bool
            where
                H: ::ridl_rt::port::Encoded<Encoding = E> + ::ridl_rt::port::Handler
                    + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
                P: super::Provider;
            #[allow(dead_code)]
            fn streams_stop<H, P>(streams: &mut Self::Streams<H, P>, h: &mut H)
            where
                H: ::ridl_rt::port::Encoded<Encoding = E> + ::ridl_rt::port::Handler
                    + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
                P: super::Provider;
        }
    }
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Widget
    where
        super::Widget: ::ridl_rt::contract::Sizes<E>,
        super::WidgetPutParams: ::ridl_rt::payload::Payload<E>,
        super::Level: ::ridl_rt::payload::Payload<E>,
        super::Reading: ::ridl_rt::payload::Payload<E>,
    {
        type Streams<H, P> = Streams<H, P>
        where
            H: ::ridl_rt::port::Encoded<Encoding = E> + ::ridl_rt::port::Handler
                + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
            P: Provider;
        fn streams_new<H, P>() -> Self::Streams<H, P>
        where
            H: ::ridl_rt::port::Encoded<Encoding = E> + ::ridl_rt::port::Handler
                + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
            P: Provider,
        {
            Streams::new()
        }
        fn streams_claim<H, P>(
            streams: &mut Self::Streams<H, P>,
            h: &mut H,
            p: &mut P,
            claim: &::ridl_rt::port::Claim,
            buf: &mut [u8],
        ) -> ::core::result::Result<(), ::ridl_rt::port::SettleError>
        where
            H: ::ridl_rt::port::Encoded<Encoding = E> + ::ridl_rt::port::Handler
                + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
            P: Provider,
        {
            streams.claim(h, p, claim, buf)
        }
        fn streams_drive<H, P>(
            streams: &mut Self::Streams<H, P>,
            h: &mut H,
            p: &mut P,
            cx: &mut ::core::task::Context<'_>,
            budget: &mut usize,
        ) -> bool
        where
            H: ::ridl_rt::port::Encoded<Encoding = E> + ::ridl_rt::port::Handler
                + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
            P: Provider,
        {
            streams.drive(h, p, cx, budget)
        }
        fn streams_take_started<H, P>(streams: &mut Self::Streams<H, P>) -> bool
        where
            H: ::ridl_rt::port::Encoded<Encoding = E> + ::ridl_rt::port::Handler
                + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
            P: Provider,
        {
            streams.take_started()
        }
        fn streams_stop<H, P>(streams: &mut Self::Streams<H, P>, h: &mut H)
        where
            H: ::ridl_rt::port::Encoded<Encoding = E> + ::ridl_rt::port::Handler
                + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
            P: Provider,
        {
            streams.stop(h)
        }
    }
    ///The traits a consumer of interface `Widget`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `with_timeout`, `set_timeout` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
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
        ///The blocking consumer face of interface `Widget`: the async `Client` with a timeout, over the same ports. Every call is `ridl_rt::task::block_on` over the async call's future, so a call parks the calling thread until its outcome or this client's timeout. The port measures the bound of a sent call and ends the call with the expired outcome when it decides that the call is lost; a runtime that also wakes the waiter then ends a blocking call with no client timeout. `ridl-loopback` expires a call only when it is read and wakes nobody when its clock is advanced, so over it a call that no provider serves returns only at this client's timeout. The timeout is `None` until `with_timeout` or `set_timeout` sets it, and with none a call returns only with its outcome, or with the expired outcome of a port that decides the call is lost and wakes the waiter. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `with_timeout` and `set_timeout` are `ridl_rt::face::Timeout`'s, all in scope through the parent module's `prelude`.
        pub struct Client<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > {
            inner: super::Client<P>,
            timeout: ::core::option::Option<::std::time::Duration>,
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > Client<P>
        where
            super::super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            /// Sets the level.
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
                let mut __call = self.inner.set_level(level);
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
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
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
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Bind for Client<P>
        where
            super::super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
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
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Face for Client<P>
        where
            super::super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Interface = super::super::Widget;
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::ConsumerFace for Client<P>
        where
            super::super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
        {}
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Timeout for Client<P>
        where
            super::super::Widget: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::WidgetPutParams: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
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
                + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
            P: super::Provider,
            super::super::Widget: ::ridl_rt::contract::Sizes<H::Encoding>,
            super::super::WidgetPutParams: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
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
/// A screen with two indexed widgets and one named widget.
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
    ///The consumer face of interface `Screen`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, in scope through `prelude`.
    pub struct Client<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: ::core::cell::RefCell<P>,
        #[allow(dead_code)]
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > Client<P>
    where
        super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        ///The number of instances of nested member `slots`.
        pub const SLOTS: ::core::primitive::usize = 2;
        /// The indexed widgets.
        ///
        ///Returns a view of instance `index` of nested member `slots`, or `None` when `index` is `Self::SLOTS` or more. The view is the nested interface's client over this client's port, which it borrows for the length of each port call, and it reads, subscribes and calls under the instance's interface number. Several views may be open at the same time.
        pub fn slots(
            &self,
            index: ::core::primitive::usize,
        ) -> ::core::option::Option<
            super::widget::Client<::ridl_rt::port::Borrowed<'_, P>>,
        > {
            const ROWS: [::core::primitive::usize; 2] = [1, 2];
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
        ///Returns a view of nested member `other`. The view is the nested interface's client over this client's port, which it borrows for the length of each port call, and it reads, subscribes and calls under the instance's interface number. Several views may be open at the same time.
        pub fn other(&self) -> super::widget::Client<::ridl_rt::port::Borrowed<'_, P>> {
            let number = <super::Screen as ::ridl_rt::contract::Interface>::NESTED[0]
                .number;
            super::widget::Client::__ridl_view(
                ::ridl_rt::port::Borrowed::new(&self.port),
                number,
            )
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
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
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Bind for Client<P>
    where
        super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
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
            Client {
                port: ::core::cell::RefCell::new(port),
                iface: <super::Screen as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        type Interface = super::Screen;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {}
    /// What an application implements to serve interface `Screen`'s calls.
    ///
    /// The calls of an instance of a nested member are served by the provider the member's accessor returns, which implements the nested interface's own `Provider`.
    pub trait Provider {
        ///The provider of the instances of nested member `slots`.
        type Slots: super::widget::Provider;
        /// The indexed widgets.
        ///
        ///Returns the provider of instance `index` of nested member `slots`, which serves the commands and queries of that instance. `serve` calls it only with an `index` below 2, the member's count.
        fn slots(&mut self, index: ::core::primitive::usize) -> &mut Self::Slots;
        ///The provider of the instances of nested member `other`.
        type Other: super::widget::Provider;
        /// The named widget.
        ///
        ///Returns the provider of nested member `other`, which serves the commands and queries of that instance.
        fn other(&mut self) -> &mut Self::Other;
    }
    pub(crate) fn dispatch<H, P>(
        h: &mut H,
        p: &mut P,
        buf: &mut [u8],
        budget: &mut usize,
        streams: &mut Streams<H, P>,
    ) -> ::core::result::Result<usize, ::ridl_rt::port::ReadError>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::StreamHandler + ::ridl_rt::port::Wakeable,
        P: Provider,
        super::Screen: ::ridl_rt::contract::Sizes<H::Encoding>,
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
                    if let ::core::option::Option::Some(index) = [1, 2]
                        .iter()
                        .position(|&row| {
                            <super::Screen as ::ridl_rt::contract::Interface>::NESTED[row]
                                .number == claim.iface
                        })
                    {
                        <super::Widget as super::widget::__ridl_face::__RidlFace<
                            H::Encoding,
                        >>::streams_claim::<
                            H,
                            P::Slots,
                        >(
                            &mut streams.slots[index],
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
                        >>::streams_claim::<
                            H,
                            P::Other,
                        >(&mut streams.other, h, <P as Provider>::other(p), &claim, buf)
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
    pub(crate) mod __ridl_streams {
        use super::*;
        pub struct Streams<H, P>
        where
            H: ::ridl_rt::port::Encoded,
            H: ::ridl_rt::port::Handler + ::ridl_rt::port::Wakeable
                + ::ridl_rt::port::StreamHandler,
            P: Provider,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                H::Encoding,
            >,
        {
            pub(super) __started: bool,
            pub(super) __port: ::core::marker::PhantomData<H>,
            pub(super) slots: [<super::super::Widget as super::super::widget::__ridl_face::__RidlFace<
                H::Encoding,
            >>::Streams<H, P::Slots>; 2],
            pub(super) other: <super::super::Widget as super::super::widget::__ridl_face::__RidlFace<
                H::Encoding,
            >>::Streams<H, P::Other>,
        }
    }
    use __ridl_streams::Streams;
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > Streams<H, P>
    where
        super::Screen: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        pub(crate) fn new() -> Self {
            Streams {
                __started: false,
                __port: ::core::marker::PhantomData,
                slots: ::core::array::from_fn(|_| <super::Widget as super::widget::__ridl_face::__RidlFace<
                    H::Encoding,
                >>::streams_new::<H, P::Slots>()),
                other: <super::Widget as super::widget::__ridl_face::__RidlFace<
                    H::Encoding,
                >>::streams_new::<H, P::Other>(),
            }
        }
        pub(crate) fn take_started(&mut self) -> bool {
            let mut started = ::core::mem::take(&mut self.__started);
            for streams in &mut self.slots {
                started
                    |= <super::Widget as super::widget::__ridl_face::__RidlFace<
                        H::Encoding,
                    >>::streams_take_started::<H, P::Slots>(streams);
            }
            started
                |= <super::Widget as super::widget::__ridl_face::__RidlFace<
                    H::Encoding,
                >>::streams_take_started::<H, P::Other>(&mut self.other);
            started
        }
        pub(crate) fn stop(&mut self, h: &mut H) {
            for streams in &mut self.slots {
                <super::Widget as super::widget::__ridl_face::__RidlFace<
                    H::Encoding,
                >>::streams_stop::<H, P::Slots>(streams, h);
            }
            <super::Widget as super::widget::__ridl_face::__RidlFace<
                H::Encoding,
            >>::streams_stop::<H, P::Other>(&mut self.other, h);
        }
    }
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > Streams<H, P>
    where
        super::Screen: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        pub(crate) fn drive(
            &mut self,
            h: &mut H,
            p: &mut P,
            cx: &mut ::core::task::Context<'_>,
            _budget: &mut usize,
        ) -> bool {
            let mut again = false;
            for (index, streams) in self.slots.iter_mut().enumerate() {
                let mut instance_budget = SERVE_BUDGET;
                again
                    |= <super::Widget as super::widget::__ridl_face::__RidlFace<
                        H::Encoding,
                    >>::streams_drive::<
                        H,
                        P::Slots,
                    >(
                        streams,
                        h,
                        <P as Provider>::slots(&mut *p, index),
                        cx,
                        &mut instance_budget,
                    );
            }
            let mut instance_budget = SERVE_BUDGET;
            again
                |= <super::Widget as super::widget::__ridl_face::__RidlFace<
                    H::Encoding,
                >>::streams_drive::<
                    H,
                    P::Other,
                >(
                    &mut self.other,
                    h,
                    <P as Provider>::other(&mut *p),
                    cx,
                    &mut instance_budget,
                );
            again
        }
    }
    /// Serves interface `Screen`'s commands and queries with `p`, over the handler port `h`, and returns the future that does the serving. `Handler::serve` is called with the interface's command and query ordinals when this function runs; a refusal is a future that is ready with `ProviderError::Serve`. Each poll of the future registers its interest in the interface's claims, then takes and settles the claims the handler has, at most 32 in one poll, so that one poll does not hold a single-threaded executor while callers keep sending. A poll that took 32 claims wakes the future's waker and is `Pending`, so the executor polls it again after other tasks have run; a poll that found no claim left before 32 is `Pending`, and wakes the future only when a stream it drives may have more to send or was started by that poll. Under `ridl_rt::task::noop_waker` that wake is discarded, so a frame loop that polls the future once per frame settles at most 32 claims per frame; a frame loop that polls with `ridl_rt::task::flag_waker` polls again while its flag was set, up to the loop's own limit of polls per frame. The future resolves only when the handler port fails, to `ProviderError::Claim`; every claim settled before the failure stays settled. `h` is held by value and `p` by `&mut` until the future is dropped.
    ///
    /// # Panics
    ///
    /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before `Handler::serve` is called. A program that must not panic makes the same comparison first, `h.catalog() == <Screen as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Screen` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
    ///
    /// # Nested members
    ///
    /// `Handler::serve` is also called under the number of each instance of nested member `slots`, `other`, with the nested interface's command and query ordinals, and each poll registers its interest in the claims of each of those numbers. A claim under an instance's number is served by the provider that the member's accessor on `Provider` returns for that instance, as the nested interface's own `serve` would serve it. A refusal of any of those calls is a future that is ready with `ProviderError::Serve`: the calls stop at the first refusal, and the numbers served before it stay registered with the handler, because `Handler` has no call that withdraws a number. The interface has no call of its own, so its own number is not served. Each instance of a nested member whose interface has a stream member or an upload runs its own streams: the same member of two instances runs at the same time, and a second call of a member of one instance that still runs is settled `Transport::Busy`. Each poll first drives the streams of the interface's own members, then those of each instance in the member's order, then takes claims. The own streams and the claims share the budget of the poll; each instance is driven under a budget of 32 of its own, so the streams of the instances before it cannot starve it or the claims. Dropping the future interrupts the streams of every instance.
    #[track_caller]
    pub fn serve<H, P>(mut h: H, p: &mut P) -> Serve<'_, H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
        super::Screen: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        check_catalog(::ridl_rt::port::Attached::catalog(&h));
        let state = match h
            .serve(
                <super::Screen as ::ridl_rt::contract::Interface>::NESTED[1].number,
                &[
                    ::ridl_rt::contract::Ordinal(1u32),
                    ::ridl_rt::contract::Ordinal(2u32),
                    ::ridl_rt::contract::Ordinal(3u32),
                    ::ridl_rt::contract::Ordinal(4u32),
                    ::ridl_rt::contract::Ordinal(5u32),
                ],
            )
            .and_then(|()| {
                h
                    .serve(
                        <super::Screen as ::ridl_rt::contract::Interface>::NESTED[2]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(1u32),
                            ::ridl_rt::contract::Ordinal(2u32),
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                            ::ridl_rt::contract::Ordinal(5u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Screen as ::ridl_rt::contract::Interface>::NESTED[0]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(1u32),
                            ::ridl_rt::contract::Ordinal(2u32),
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                            ::ridl_rt::contract::Ordinal(5u32),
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
            streams: Streams::new(),
        }
    }
    ///The future `serve` returns over interface `Screen`. It holds the handler, the provider, and the claim buffer of `<Screen as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the encoding the handler port carries. It never resolves to `Ok`, and polling it again after it resolved panics.
    #[must_use = "claims are served only while the future is polled"]
    pub struct Serve<
        'a,
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    >
    where
        super::Screen: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        handler: H,
        provider: &'a mut P,
        buf: <super::Screen as ::ridl_rt::contract::Sizes<H::Encoding>>::ClaimBuffer,
        state: ServeState,
        streams: Streams<H, P>,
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
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > ::core::marker::Unpin for Serve<'_, H, P>
    where
        super::Screen: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {}
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > ::core::future::Future for Serve<'_, H, P>
    where
        super::Screen: ::ridl_rt::contract::Sizes<H::Encoding>,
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
                                <super::Screen as ::ridl_rt::contract::Interface>::NESTED[0]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    let mut budget = SERVE_BUDGET;
                    let again = this
                        .streams
                        .drive(&mut this.handler, &mut *this.provider, cx, &mut budget);
                    match dispatch(
                        &mut this.handler,
                        &mut *this.provider,
                        ::core::convert::AsMut::as_mut(&mut this.buf),
                        &mut budget,
                        &mut this.streams,
                    ) {
                        Ok(_) => {
                            if this.streams.take_started() || budget == 0 || again {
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
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > ::core::ops::Drop for Serve<'_, H, P>
    where
        super::Screen: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        fn drop(&mut self) {
            self.streams.stop(&mut self.handler);
        }
    }
    pub(crate) mod __ridl_face {
        pub trait __RidlFace<E: ::ridl_rt::encoding::Encoding> {}
    }
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Screen
    where
        super::Screen: ::ridl_rt::contract::Sizes<E>,
    {}
    ///The traits a consumer of interface `Screen`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `with_timeout`, `set_timeout` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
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
        ///The blocking consumer face of interface `Screen`: the async `Client` with a timeout, over the same ports. Every call is `ridl_rt::task::block_on` over the async call's future, so a call parks the calling thread until its outcome or this client's timeout. The port measures the bound of a sent call and ends the call with the expired outcome when it decides that the call is lost; a runtime that also wakes the waiter then ends a blocking call with no client timeout. `ridl-loopback` expires a call only when it is read and wakes nobody when its clock is advanced, so over it a call that no provider serves returns only at this client's timeout. The timeout is `None` until `with_timeout` or `set_timeout` sets it, and with none a call returns only with its outcome, or with the expired outcome of a port that decides the call is lost and wakes the waiter. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `with_timeout` and `set_timeout` are `ridl_rt::face::Timeout`'s, all in scope through the parent module's `prelude`.
        pub struct Client<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > {
            inner: super::Client<P>,
            timeout: ::core::option::Option<::std::time::Duration>,
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > Client<P>
        where
            super::super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            /// The indexed widgets.
            ///
            ///Returns a view of instance `index` of nested member `slots`, as `super::Client::slots` does, or `None` when `index` is `super::Client::SLOTS` or more. The view is the nested interface's blocking client, with this client's timeout.
            pub fn slots(
                &self,
                index: ::core::primitive::usize,
            ) -> ::core::option::Option<
                super::super::widget::blocking::Client<::ridl_rt::port::Borrowed<'_, P>>,
            > {
                self.inner
                    .slots(index)
                    .map(|view| super::super::widget::blocking::Client::__ridl_view(
                        view,
                        self.timeout,
                    ))
            }
            /// The named widget.
            ///
            ///Returns a view of nested member `other`, as `super::Client::other` does. The view is the nested interface's blocking client, with this client's timeout.
            pub fn other(
                &self,
            ) -> super::super::widget::blocking::Client<
                ::ridl_rt::port::Borrowed<'_, P>,
            > {
                super::super::widget::blocking::Client::__ridl_view(
                    self.inner.other(),
                    self.timeout,
                )
            }
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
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
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Bind for Client<P>
        where
            super::super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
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
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Face for Client<P>
        where
            super::super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            type Interface = super::super::Screen;
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::ConsumerFace for Client<P>
        where
            super::super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {}
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Timeout for Client<P>
        where
            super::super::Screen: ::ridl_rt::contract::Sizes<P::Encoding>,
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
                + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
            P: super::Provider,
            super::super::Screen: ::ridl_rt::contract::Sizes<H::Encoding>,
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
/// A wall of sixteen widgets, as many as the loopback's call table holds, so
/// that all of them stream at once.
///
///The generated interaction face of interface `Wall`.
#[allow(clippy::module_inception)]
pub mod wall {
    #[track_caller]
    fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
        let expected = <super::Wall as ::ridl_rt::contract::Interface>::CATALOG;
        if *found != *expected {
            ::core::panic!(
                "the face of interface `Wall` was generated from catalog {:?}, but the port is attached to catalog {:?}",
                expected, found
            );
        }
    }
    ///The consumer face of interface `Wall`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, in scope through `prelude`.
    pub struct Client<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: ::core::cell::RefCell<P>,
        #[allow(dead_code)]
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > Client<P>
    where
        super::Wall: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        ///The number of instances of nested member `tiles`.
        pub const TILES: ::core::primitive::usize = 16;
        /// The tiles.
        ///
        ///Returns a view of instance `index` of nested member `tiles`, or `None` when `index` is `Self::TILES` or more. The view is the nested interface's client over this client's port, which it borrows for the length of each port call, and it reads, subscribes and calls under the instance's interface number. Several views may be open at the same time.
        pub fn tiles(
            &self,
            index: ::core::primitive::usize,
        ) -> ::core::option::Option<
            super::widget::Client<::ridl_rt::port::Borrowed<'_, P>>,
        > {
            const ROWS: [::core::primitive::usize; 16] = [
                0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
            ];
            if index >= Self::TILES {
                return ::core::option::Option::None;
            }
            let number = <super::Wall as ::ridl_rt::contract::Interface>::NESTED[ROWS[index]]
                .number;
            ::core::option::Option::Some(
                super::widget::Client::__ridl_view(
                    ::ridl_rt::port::Borrowed::new(&self.port),
                    number,
                ),
            )
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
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
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Bind for Client<P>
    where
        super::Wall: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        type Port = P;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Wall as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Wall` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: P) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            Client {
                port: ::core::cell::RefCell::new(port),
                iface: <super::Wall as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::Wall: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        type Interface = super::Wall;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::Wall: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {}
    /// What an application implements to serve interface `Wall`'s calls.
    ///
    /// The calls of an instance of a nested member are served by the provider the member's accessor returns, which implements the nested interface's own `Provider`.
    pub trait Provider {
        ///The provider of the instances of nested member `tiles`.
        type Tiles: super::widget::Provider;
        /// The tiles.
        ///
        ///Returns the provider of instance `index` of nested member `tiles`, which serves the commands and queries of that instance. `serve` calls it only with an `index` below 16, the member's count.
        fn tiles(&mut self, index: ::core::primitive::usize) -> &mut Self::Tiles;
    }
    pub(crate) fn dispatch<H, P>(
        h: &mut H,
        p: &mut P,
        buf: &mut [u8],
        budget: &mut usize,
        streams: &mut Streams<H, P>,
    ) -> ::core::result::Result<usize, ::ridl_rt::port::ReadError>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::StreamHandler + ::ridl_rt::port::Wakeable,
        P: Provider,
        super::Wall: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        if buf.len()
            < <super::Wall as ::ridl_rt::contract::Sizes<H::Encoding>>::MAX_BUFFER_SIZE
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
                    if let ::core::option::Option::Some(index) = [
                        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
                    ]
                        .iter()
                        .position(|&row| {
                            <super::Wall as ::ridl_rt::contract::Interface>::NESTED[row]
                                .number == claim.iface
                        })
                    {
                        <super::Widget as super::widget::__ridl_face::__RidlFace<
                            H::Encoding,
                        >>::streams_claim::<
                            H,
                            P::Tiles,
                        >(
                            &mut streams.tiles[index],
                            h,
                            <P as Provider>::tiles(p, index),
                            &claim,
                            buf,
                        )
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
    pub(crate) mod __ridl_streams {
        use super::*;
        pub struct Streams<H, P>
        where
            H: ::ridl_rt::port::Encoded,
            H: ::ridl_rt::port::Handler + ::ridl_rt::port::Wakeable
                + ::ridl_rt::port::StreamHandler,
            P: Provider,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                H::Encoding,
            >,
        {
            pub(super) __started: bool,
            pub(super) __port: ::core::marker::PhantomData<H>,
            pub(super) tiles: [<super::super::Widget as super::super::widget::__ridl_face::__RidlFace<
                H::Encoding,
            >>::Streams<H, P::Tiles>; 16],
        }
    }
    use __ridl_streams::Streams;
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > Streams<H, P>
    where
        super::Wall: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        pub(crate) fn new() -> Self {
            Streams {
                __started: false,
                __port: ::core::marker::PhantomData,
                tiles: ::core::array::from_fn(|_| <super::Widget as super::widget::__ridl_face::__RidlFace<
                    H::Encoding,
                >>::streams_new::<H, P::Tiles>()),
            }
        }
        pub(crate) fn take_started(&mut self) -> bool {
            let mut started = ::core::mem::take(&mut self.__started);
            for streams in &mut self.tiles {
                started
                    |= <super::Widget as super::widget::__ridl_face::__RidlFace<
                        H::Encoding,
                    >>::streams_take_started::<H, P::Tiles>(streams);
            }
            started
        }
        pub(crate) fn stop(&mut self, h: &mut H) {
            for streams in &mut self.tiles {
                <super::Widget as super::widget::__ridl_face::__RidlFace<
                    H::Encoding,
                >>::streams_stop::<H, P::Tiles>(streams, h);
            }
        }
    }
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > Streams<H, P>
    where
        super::Wall: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        pub(crate) fn drive(
            &mut self,
            h: &mut H,
            p: &mut P,
            cx: &mut ::core::task::Context<'_>,
            _budget: &mut usize,
        ) -> bool {
            let mut again = false;
            for (index, streams) in self.tiles.iter_mut().enumerate() {
                let mut instance_budget = SERVE_BUDGET;
                again
                    |= <super::Widget as super::widget::__ridl_face::__RidlFace<
                        H::Encoding,
                    >>::streams_drive::<
                        H,
                        P::Tiles,
                    >(
                        streams,
                        h,
                        <P as Provider>::tiles(&mut *p, index),
                        cx,
                        &mut instance_budget,
                    );
            }
            again
        }
    }
    /// Serves interface `Wall`'s commands and queries with `p`, over the handler port `h`, and returns the future that does the serving. `Handler::serve` is called with the interface's command and query ordinals when this function runs; a refusal is a future that is ready with `ProviderError::Serve`. Each poll of the future registers its interest in the interface's claims, then takes and settles the claims the handler has, at most 32 in one poll, so that one poll does not hold a single-threaded executor while callers keep sending. A poll that took 32 claims wakes the future's waker and is `Pending`, so the executor polls it again after other tasks have run; a poll that found no claim left before 32 is `Pending`, and wakes the future only when a stream it drives may have more to send or was started by that poll. Under `ridl_rt::task::noop_waker` that wake is discarded, so a frame loop that polls the future once per frame settles at most 32 claims per frame; a frame loop that polls with `ridl_rt::task::flag_waker` polls again while its flag was set, up to the loop's own limit of polls per frame. The future resolves only when the handler port fails, to `ProviderError::Claim`; every claim settled before the failure stays settled. `h` is held by value and `p` by `&mut` until the future is dropped.
    ///
    /// # Panics
    ///
    /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before `Handler::serve` is called. A program that must not panic makes the same comparison first, `h.catalog() == <Wall as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Wall` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
    ///
    /// # Nested members
    ///
    /// `Handler::serve` is also called under the number of each instance of nested member `tiles`, with the nested interface's command and query ordinals, and each poll registers its interest in the claims of each of those numbers. A claim under an instance's number is served by the provider that the member's accessor on `Provider` returns for that instance, as the nested interface's own `serve` would serve it. A refusal of any of those calls is a future that is ready with `ProviderError::Serve`: the calls stop at the first refusal, and the numbers served before it stay registered with the handler, because `Handler` has no call that withdraws a number. The interface has no call of its own, so its own number is not served. Each instance of a nested member whose interface has a stream member or an upload runs its own streams: the same member of two instances runs at the same time, and a second call of a member of one instance that still runs is settled `Transport::Busy`. Each poll first drives the streams of the interface's own members, then those of each instance in the member's order, then takes claims. The own streams and the claims share the budget of the poll; each instance is driven under a budget of 32 of its own, so the streams of the instances before it cannot starve it or the claims. Dropping the future interrupts the streams of every instance.
    #[track_caller]
    pub fn serve<H, P>(mut h: H, p: &mut P) -> Serve<'_, H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
        super::Wall: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        check_catalog(::ridl_rt::port::Attached::catalog(&h));
        let state = match h
            .serve(
                <super::Wall as ::ridl_rt::contract::Interface>::NESTED[0].number,
                &[
                    ::ridl_rt::contract::Ordinal(1u32),
                    ::ridl_rt::contract::Ordinal(2u32),
                    ::ridl_rt::contract::Ordinal(3u32),
                    ::ridl_rt::contract::Ordinal(4u32),
                    ::ridl_rt::contract::Ordinal(5u32),
                ],
            )
            .and_then(|()| {
                h
                    .serve(
                        <super::Wall as ::ridl_rt::contract::Interface>::NESTED[1]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(1u32),
                            ::ridl_rt::contract::Ordinal(2u32),
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                            ::ridl_rt::contract::Ordinal(5u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Wall as ::ridl_rt::contract::Interface>::NESTED[2]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(1u32),
                            ::ridl_rt::contract::Ordinal(2u32),
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                            ::ridl_rt::contract::Ordinal(5u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Wall as ::ridl_rt::contract::Interface>::NESTED[3]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(1u32),
                            ::ridl_rt::contract::Ordinal(2u32),
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                            ::ridl_rt::contract::Ordinal(5u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Wall as ::ridl_rt::contract::Interface>::NESTED[4]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(1u32),
                            ::ridl_rt::contract::Ordinal(2u32),
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                            ::ridl_rt::contract::Ordinal(5u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Wall as ::ridl_rt::contract::Interface>::NESTED[5]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(1u32),
                            ::ridl_rt::contract::Ordinal(2u32),
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                            ::ridl_rt::contract::Ordinal(5u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Wall as ::ridl_rt::contract::Interface>::NESTED[6]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(1u32),
                            ::ridl_rt::contract::Ordinal(2u32),
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                            ::ridl_rt::contract::Ordinal(5u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Wall as ::ridl_rt::contract::Interface>::NESTED[7]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(1u32),
                            ::ridl_rt::contract::Ordinal(2u32),
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                            ::ridl_rt::contract::Ordinal(5u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Wall as ::ridl_rt::contract::Interface>::NESTED[8]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(1u32),
                            ::ridl_rt::contract::Ordinal(2u32),
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                            ::ridl_rt::contract::Ordinal(5u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Wall as ::ridl_rt::contract::Interface>::NESTED[9]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(1u32),
                            ::ridl_rt::contract::Ordinal(2u32),
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                            ::ridl_rt::contract::Ordinal(5u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Wall as ::ridl_rt::contract::Interface>::NESTED[10]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(1u32),
                            ::ridl_rt::contract::Ordinal(2u32),
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                            ::ridl_rt::contract::Ordinal(5u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Wall as ::ridl_rt::contract::Interface>::NESTED[11]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(1u32),
                            ::ridl_rt::contract::Ordinal(2u32),
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                            ::ridl_rt::contract::Ordinal(5u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Wall as ::ridl_rt::contract::Interface>::NESTED[12]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(1u32),
                            ::ridl_rt::contract::Ordinal(2u32),
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                            ::ridl_rt::contract::Ordinal(5u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Wall as ::ridl_rt::contract::Interface>::NESTED[13]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(1u32),
                            ::ridl_rt::contract::Ordinal(2u32),
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                            ::ridl_rt::contract::Ordinal(5u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Wall as ::ridl_rt::contract::Interface>::NESTED[14]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(1u32),
                            ::ridl_rt::contract::Ordinal(2u32),
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                            ::ridl_rt::contract::Ordinal(5u32),
                        ],
                    )
            })
            .and_then(|()| {
                h
                    .serve(
                        <super::Wall as ::ridl_rt::contract::Interface>::NESTED[15]
                            .number,
                        &[
                            ::ridl_rt::contract::Ordinal(1u32),
                            ::ridl_rt::contract::Ordinal(2u32),
                            ::ridl_rt::contract::Ordinal(3u32),
                            ::ridl_rt::contract::Ordinal(4u32),
                            ::ridl_rt::contract::Ordinal(5u32),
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
            buf: <super::Wall as ::ridl_rt::contract::Sizes<H::Encoding>>::CLAIM_BUFFER,
            state,
            streams: Streams::new(),
        }
    }
    ///The future `serve` returns over interface `Wall`. It holds the handler, the provider, and the claim buffer of `<Wall as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the encoding the handler port carries. It never resolves to `Ok`, and polling it again after it resolved panics.
    #[must_use = "claims are served only while the future is polled"]
    pub struct Serve<
        'a,
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    >
    where
        super::Wall: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        handler: H,
        provider: &'a mut P,
        buf: <super::Wall as ::ridl_rt::contract::Sizes<H::Encoding>>::ClaimBuffer,
        state: ServeState,
        streams: Streams<H, P>,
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
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > ::core::marker::Unpin for Serve<'_, H, P>
    where
        super::Wall: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {}
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > ::core::future::Future for Serve<'_, H, P>
    where
        super::Wall: ::ridl_rt::contract::Sizes<H::Encoding>,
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
                                <super::Wall as ::ridl_rt::contract::Interface>::NESTED[0]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Wall as ::ridl_rt::contract::Interface>::NESTED[1]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Wall as ::ridl_rt::contract::Interface>::NESTED[2]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Wall as ::ridl_rt::contract::Interface>::NESTED[3]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Wall as ::ridl_rt::contract::Interface>::NESTED[4]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Wall as ::ridl_rt::contract::Interface>::NESTED[5]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Wall as ::ridl_rt::contract::Interface>::NESTED[6]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Wall as ::ridl_rt::contract::Interface>::NESTED[7]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Wall as ::ridl_rt::contract::Interface>::NESTED[8]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Wall as ::ridl_rt::contract::Interface>::NESTED[9]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Wall as ::ridl_rt::contract::Interface>::NESTED[10]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Wall as ::ridl_rt::contract::Interface>::NESTED[11]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Wall as ::ridl_rt::contract::Interface>::NESTED[12]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Wall as ::ridl_rt::contract::Interface>::NESTED[13]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Wall as ::ridl_rt::contract::Interface>::NESTED[14]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Wall as ::ridl_rt::contract::Interface>::NESTED[15]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    let mut budget = SERVE_BUDGET;
                    let again = this
                        .streams
                        .drive(&mut this.handler, &mut *this.provider, cx, &mut budget);
                    match dispatch(
                        &mut this.handler,
                        &mut *this.provider,
                        ::core::convert::AsMut::as_mut(&mut this.buf),
                        &mut budget,
                        &mut this.streams,
                    ) {
                        Ok(_) => {
                            if this.streams.take_started() || budget == 0 || again {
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
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > ::core::ops::Drop for Serve<'_, H, P>
    where
        super::Wall: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        fn drop(&mut self) {
            self.streams.stop(&mut self.handler);
        }
    }
    pub(crate) mod __ridl_face {
        pub trait __RidlFace<E: ::ridl_rt::encoding::Encoding> {}
    }
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Wall
    where
        super::Wall: ::ridl_rt::contract::Sizes<E>,
    {}
    ///The traits a consumer of interface `Wall`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `with_timeout`, `set_timeout` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
        #[cfg(feature = "std")]
        pub use ::ridl_rt::face::Timeout;
    }
    ///The blocking face of interface `Wall`, under the crate's `std` feature: `Client`, and `serve` when the interface declares a command or a query, as `ridl_rt::task::block_on` over the async face's futures, each bounded by a timeout. What a call does is the future's; this module adds the thread's wait and the timeout.
    #[cfg(feature = "std")]
    pub mod blocking {
        fn __deadline_after(
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::option::Option<::std::time::Instant> {
            timeout.and_then(|timeout| ::std::time::Instant::now().checked_add(timeout))
        }
        ///The blocking consumer face of interface `Wall`: the async `Client` with a timeout, over the same ports. Every call is `ridl_rt::task::block_on` over the async call's future, so a call parks the calling thread until its outcome or this client's timeout. The port measures the bound of a sent call and ends the call with the expired outcome when it decides that the call is lost; a runtime that also wakes the waiter then ends a blocking call with no client timeout. `ridl-loopback` expires a call only when it is read and wakes nobody when its clock is advanced, so over it a call that no provider serves returns only at this client's timeout. The timeout is `None` until `with_timeout` or `set_timeout` sets it, and with none a call returns only with its outcome, or with the expired outcome of a port that decides the call is lost and wakes the waiter. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `with_timeout` and `set_timeout` are `ridl_rt::face::Timeout`'s, all in scope through the parent module's `prelude`.
        pub struct Client<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > {
            inner: super::Client<P>,
            timeout: ::core::option::Option<::std::time::Duration>,
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > Client<P>
        where
            super::super::Wall: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            /// The tiles.
            ///
            ///Returns a view of instance `index` of nested member `tiles`, as `super::Client::tiles` does, or `None` when `index` is `super::Client::TILES` or more. The view is the nested interface's blocking client, with this client's timeout.
            pub fn tiles(
                &self,
                index: ::core::primitive::usize,
            ) -> ::core::option::Option<
                super::super::widget::blocking::Client<::ridl_rt::port::Borrowed<'_, P>>,
            > {
                self.inner
                    .tiles(index)
                    .map(|view| super::super::widget::blocking::Client::__ridl_view(
                        view,
                        self.timeout,
                    ))
            }
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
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
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Bind for Client<P>
        where
            super::super::Wall: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            type Port = P;
            /// Binds the face to a port, with no timeout. The port is held by value: pass a handle, or a `&mut` borrow of one.
            ///
            /// # Panics
            ///
            /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::Client`'s `new`. A program that must not panic makes the same comparison first, `port.catalog() == <Wall as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Wall` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
            #[track_caller]
            fn new(port: P) -> Self {
                Client {
                    inner: <super::Client<P> as ::ridl_rt::face::Bind>::new(port),
                    timeout: None,
                }
            }
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Face for Client<P>
        where
            super::super::Wall: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            type Interface = super::super::Wall;
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::ConsumerFace for Client<P>
        where
            super::super::Wall: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {}
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Timeout for Client<P>
        where
            super::super::Wall: ::ridl_rt::contract::Sizes<P::Encoding>,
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
        /// Serves interface `Wall`'s commands and queries with `p`, over the handler port `h`, on the calling thread, until the handler port fails or `timeout` passes: it is `block_on` over `serve`. A failure is returned as `serve`'s future resolves to it; the timeout is `Ok(())`, so a loop that also does other work can call this repeatedly. With `None` it returns only on a failure. `h` is dropped when this returns.
        ///
        /// # Panics
        ///
        /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::serve`. A program that must not panic makes the same comparison first, `h.catalog() == <Wall as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Wall` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        pub fn serve<H, P>(
            h: H,
            p: &mut P,
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::result::Result<(), ::ridl_rt::error::ProviderError>
        where
            H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
                + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
            P: super::Provider,
            super::super::Wall: ::ridl_rt::contract::Sizes<H::Encoding>,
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
