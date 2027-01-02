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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PumpSumParams {}
#[allow(clippy::derivable_impls)]
impl ::core::default::Default for PumpSumParams {
    fn default() -> Self {
        PumpSumParams {}
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PumpPipeParams {}
#[allow(clippy::derivable_impls)]
impl ::core::default::Default for PumpPipeParams {
    fn default() -> Self {
        PumpPipeParams {}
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
/// A `PumpSumParams` value in FlatBuffers bytes, read in place without copying it.
///
/// A scalar, a string, a byte sequence and a nested table are
/// read in place and allocate nothing. A union and a collection
/// are decoded on access instead: a union's arms and a
/// collection's elements have no one view type to hand back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(deprecated)]
pub struct PumpSumParamsFbView<'a> {
    pub(crate) buf: &'a [::core::primitive::u8],
    pub(crate) table: ::core::primitive::usize,
}
#[allow(deprecated)]
impl<'a> ::ridl_rt::payload::View<'a> for PumpSumParamsFbView<'a> {
    fn bytes(&self) -> &'a [::core::primitive::u8] {
        self.buf
    }
}
#[allow(deprecated)]
impl<'a> PumpSumParamsFbView<'a> {}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_encode_PumpSumParams(
    _value: &PumpSumParams,
    builder: &mut ::ridl_rt::flatbuffers::Builder<'_>,
) -> ::core::result::Result<
    ::ridl_rt::flatbuffers::Pos,
    ::ridl_rt::payload::EncodeError,
> {
    builder.push_table(4usize, 4usize, 0u16, &[])
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_verify_PumpSumParams(
    _buf: &[::core::primitive::u8],
    _table: ::core::primitive::usize,
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_decode_PumpSumParams(
    _buf: &[::core::primitive::u8],
    _table: ::core::primitive::usize,
) -> PumpSumParams {
    PumpSumParams {}
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for PumpSumParams {
    /// The largest FlatBuffers buffer any legal `PumpSumParams` encodes to: 33 bytes.
    const MAX_SIZE: ::core::primitive::usize = 33usize;
    type Buffer = [::core::primitive::u8; 33usize];
    const BUFFER: Self::Buffer = [0u8; 33usize];
    type View<'a> = PumpSumParamsFbView<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, PumpSumParamsFbView<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let mut builder = ::ridl_rt::flatbuffers::Builder::new(out);
        let __root = __ridl_fb_encode_PumpSumParams(self, &mut builder)?;
        let bytes = builder.finish(__root, 8usize)?;
        let table = ::ridl_rt::flatbuffers::root(bytes).unwrap_or(0usize);
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: PumpSumParamsFbView {
                buf: bytes,
                table,
            },
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<
        PumpSumParamsFbView<'_>,
        ::ridl_rt::payload::VerifyError,
    > {
        let table = ::ridl_rt::flatbuffers::root(buf)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        __ridl_fb_verify_PumpSumParams(buf, table)?;
        ::core::result::Result::Ok(PumpSumParamsFbView { buf, table })
    }
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::FlatBuffers>,
    ) -> Self {
        let __view = r.view();
        __ridl_fb_decode_PumpSumParams(__view.buf, __view.table)
    }
}
/// A `PumpPipeParams` value in FlatBuffers bytes, read in place without copying it.
///
/// A scalar, a string, a byte sequence and a nested table are
/// read in place and allocate nothing. A union and a collection
/// are decoded on access instead: a union's arms and a
/// collection's elements have no one view type to hand back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(deprecated)]
pub struct PumpPipeParamsFbView<'a> {
    pub(crate) buf: &'a [::core::primitive::u8],
    pub(crate) table: ::core::primitive::usize,
}
#[allow(deprecated)]
impl<'a> ::ridl_rt::payload::View<'a> for PumpPipeParamsFbView<'a> {
    fn bytes(&self) -> &'a [::core::primitive::u8] {
        self.buf
    }
}
#[allow(deprecated)]
impl<'a> PumpPipeParamsFbView<'a> {}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_encode_PumpPipeParams(
    _value: &PumpPipeParams,
    builder: &mut ::ridl_rt::flatbuffers::Builder<'_>,
) -> ::core::result::Result<
    ::ridl_rt::flatbuffers::Pos,
    ::ridl_rt::payload::EncodeError,
> {
    builder.push_table(4usize, 4usize, 0u16, &[])
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_verify_PumpPipeParams(
    _buf: &[::core::primitive::u8],
    _table: ::core::primitive::usize,
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_decode_PumpPipeParams(
    _buf: &[::core::primitive::u8],
    _table: ::core::primitive::usize,
) -> PumpPipeParams {
    PumpPipeParams {}
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for PumpPipeParams {
    /// The largest FlatBuffers buffer any legal `PumpPipeParams` encodes to: 33 bytes.
    const MAX_SIZE: ::core::primitive::usize = 33usize;
    type Buffer = [::core::primitive::u8; 33usize];
    const BUFFER: Self::Buffer = [0u8; 33usize];
    type View<'a> = PumpPipeParamsFbView<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, PumpPipeParamsFbView<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let mut builder = ::ridl_rt::flatbuffers::Builder::new(out);
        let __root = __ridl_fb_encode_PumpPipeParams(self, &mut builder)?;
        let bytes = builder.finish(__root, 8usize)?;
        let table = ::ridl_rt::flatbuffers::root(bytes).unwrap_or(0usize);
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: PumpPipeParamsFbView {
                buf: bytes,
                table,
            },
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<
        PumpPipeParamsFbView<'_>,
        ::ridl_rt::payload::VerifyError,
    > {
        let table = ::ridl_rt::flatbuffers::root(buf)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        __ridl_fb_verify_PumpPipeParams(buf, table)?;
        ::core::result::Result::Ok(PumpPipeParamsFbView { buf, table })
    }
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::FlatBuffers>,
    ) -> Self {
        let __view = r.view();
        __ridl_fb_decode_PumpPipeParams(__view.buf, __view.table)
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
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_len_PumpSumParams(
    _value: &PumpSumParams,
) -> ::core::primitive::usize {
    0usize
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_encode_PumpSumParams(
    _value: &PumpSumParams,
    _writer: &mut ::ridl_rt::proto3::Writer<'_>,
) -> ::core::result::Result<(), ::ridl_rt::payload::EncodeError> {
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_verify_PumpSumParams(
    buf: &[::core::primitive::u8],
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    let mut __reader = ::ridl_rt::proto3::Reader::new(buf);
    while let ::core::option::Option::Some(__field) = __reader.next() {
        __field.map_err(::ridl_rt::payload::VerifyError::Structure)?;
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_decode_PumpSumParams(
    _buf: &[::core::primitive::u8],
) -> PumpSumParams {
    PumpSumParams {}
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for PumpSumParams {
    /// The largest proto3 message any legal `PumpSumParams` encodes to: 0 bytes.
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
        let __needed = __ridl_pb_len_PumpSumParams(self);
        ::ridl_rt::proto3::check_capacity(__needed, out)?;
        let mut __writer = ::ridl_rt::proto3::Writer::new(out);
        __ridl_pb_encode_PumpSumParams(self, &mut __writer)?;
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
        __ridl_pb_verify_PumpSumParams(buf)?;
        ::core::result::Result::Ok(::ridl_rt::proto3::Verified::new(buf))
    }
    #[allow(clippy::collapsible_if)]
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::Proto3>,
    ) -> Self {
        __ridl_pb_decode_PumpSumParams(::ridl_rt::payload::View::bytes(r.view()))
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_len_PumpPipeParams(
    _value: &PumpPipeParams,
) -> ::core::primitive::usize {
    0usize
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_encode_PumpPipeParams(
    _value: &PumpPipeParams,
    _writer: &mut ::ridl_rt::proto3::Writer<'_>,
) -> ::core::result::Result<(), ::ridl_rt::payload::EncodeError> {
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_verify_PumpPipeParams(
    buf: &[::core::primitive::u8],
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    let mut __reader = ::ridl_rt::proto3::Reader::new(buf);
    while let ::core::option::Option::Some(__field) = __reader.next() {
        __field.map_err(::ridl_rt::payload::VerifyError::Structure)?;
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_decode_PumpPipeParams(
    _buf: &[::core::primitive::u8],
) -> PumpPipeParams {
    PumpPipeParams {}
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for PumpPipeParams {
    /// The largest proto3 message any legal `PumpPipeParams` encodes to: 0 bytes.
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
        let __needed = __ridl_pb_len_PumpPipeParams(self);
        ::ridl_rt::proto3::check_capacity(__needed, out)?;
        let mut __writer = ::ridl_rt::proto3::Writer::new(out);
        __ridl_pb_encode_PumpPipeParams(self, &mut __writer)?;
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
        __ridl_pb_verify_PumpPipeParams(buf)?;
        ::core::result::Result::Ok(::ridl_rt::proto3::Verified::new(buf))
    }
    #[allow(clippy::collapsible_if)]
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::Proto3>,
    ) -> Self {
        __ridl_pb_decode_PumpPipeParams(::ridl_rt::payload::View::bytes(r.view()))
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
            5, 222, 245, 27, 175, 184, 118, 180, 155, 133, 151, 232, 116, 80, 222, 162,
            97, 40, 159, 92, 194, 137, 111, 116, 194, 197, 100, 141, 211, 47, 150, 97,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            85, 37, 83, 245, 232, 251, 228, 166, 153, 253, 109, 75, 186, 104, 176, 33,
            105, 178, 41, 53, 181, 214, 69, 123, 41, 34, 83, 79, 54, 31, 171, 204,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(
        66,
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
            5, 222, 245, 27, 175, 184, 118, 180, 155, 133, 151, 232, 116, 80, 222, 162,
            97, 40, 159, 92, 194, 137, 111, 116, 194, 197, 100, 141, 211, 47, 150, 97,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            88, 18, 30, 182, 220, 185, 24, 209, 85, 218, 3, 113, 198, 86, 228, 172, 69,
            209, 80, 64, 166, 243, 99, 149, 56, 133, 188, 31, 32, 154, 191, 141,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(
        42,
    );
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Screen";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[];
    const NESTED: &'static [::ridl_rt::contract::NestedInstance] = &[
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(43),
            "Screen.other",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(44),
            "Screen.slots.0",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(45),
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
        ::ridl_rt::contract::InterfaceNo(44),
        ::ridl_rt::contract::InterfaceNo(45),
    ];
}
#[doc(hidden)]
pub struct ScreenOther;
impl ::ridl_rt::contract::NestedMember for ScreenOther {
    type Outer = Screen;
    type Iface = Widget;
    const INSTANCES: &'static [::ridl_rt::contract::InterfaceNo] = &[
        ::ridl_rt::contract::InterfaceNo(43),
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
            5, 222, 245, 27, 175, 184, 118, 180, 155, 133, 151, 232, 116, 80, 222, 162,
            97, 40, 159, 92, 194, 137, 111, 116, 194, 197, 100, 141, 211, 47, 150, 97,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            3, 86, 166, 160, 242, 227, 168, 85, 249, 50, 11, 4, 107, 156, 205, 62, 108,
            218, 165, 15, 245, 144, 142, 13, 103, 131, 186, 205, 140, 146, 9, 162,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(
        49,
    );
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Wall";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[];
    const NESTED: &'static [::ridl_rt::contract::NestedInstance] = &[
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(50),
            "Wall.tiles.0",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(51),
            "Wall.tiles.1",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(52),
            "Wall.tiles.2",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(53),
            "Wall.tiles.3",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(54),
            "Wall.tiles.4",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(55),
            "Wall.tiles.5",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(56),
            "Wall.tiles.6",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(57),
            "Wall.tiles.7",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(58),
            "Wall.tiles.8",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(59),
            "Wall.tiles.9",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(60),
            "Wall.tiles.10",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(61),
            "Wall.tiles.11",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(62),
            "Wall.tiles.12",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(63),
            "Wall.tiles.13",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(64),
            "Wall.tiles.14",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(65),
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
        ::ridl_rt::contract::InterfaceNo(50),
        ::ridl_rt::contract::InterfaceNo(51),
        ::ridl_rt::contract::InterfaceNo(52),
        ::ridl_rt::contract::InterfaceNo(53),
        ::ridl_rt::contract::InterfaceNo(54),
        ::ridl_rt::contract::InterfaceNo(55),
        ::ridl_rt::contract::InterfaceNo(56),
        ::ridl_rt::contract::InterfaceNo(57),
        ::ridl_rt::contract::InterfaceNo(58),
        ::ridl_rt::contract::InterfaceNo(59),
        ::ridl_rt::contract::InterfaceNo(60),
        ::ridl_rt::contract::InterfaceNo(61),
        ::ridl_rt::contract::InterfaceNo(62),
        ::ridl_rt::contract::InterfaceNo(63),
        ::ridl_rt::contract::InterfaceNo(64),
        ::ridl_rt::contract::InterfaceNo(65),
    ];
}
/// Descriptor for interface `Hall`: its catalog, number, name and members, as `ridl_rt::contract::Interface`.
///
/// Its size table in FlatBuffers is `<Hall as Sizes<FlatBuffers>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
///
/// Its size table in proto3 is `<Hall as Sizes<Proto3>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
pub struct Hall;
impl ::ridl_rt::contract::Interface for Hall {
    const CATALOG: &'static ::ridl_rt::contract::CatalogRef = &::ridl_rt::contract::CatalogRef {
        name: "nested.streams",
        hash: ::ridl_rt::contract::CatalogHash([
            5, 222, 245, 27, 175, 184, 118, 180, 155, 133, 151, 232, 116, 80, 222, 162,
            97, 40, 159, 92, 194, 137, 111, 116, 194, 197, 100, 141, 211, 47, 150, 97,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            134, 187, 33, 39, 217, 55, 125, 153, 84, 91, 155, 253, 151, 1, 124, 199, 44,
            133, 181, 36, 253, 230, 234, 237, 161, 71, 134, 150, 22, 250, 99, 209,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(1);
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Hall";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[];
    const NESTED: &'static [::ridl_rt::contract::NestedInstance] = &[
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(2),
            "Hall.tiles.0",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(3),
            "Hall.tiles.1",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(4),
            "Hall.tiles.2",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(5),
            "Hall.tiles.3",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(6),
            "Hall.tiles.4",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(7),
            "Hall.tiles.5",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(8),
            "Hall.tiles.6",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(9),
            "Hall.tiles.7",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(10),
            "Hall.tiles.8",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(11),
            "Hall.tiles.9",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(12),
            "Hall.tiles.10",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(13),
            "Hall.tiles.11",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(14),
            "Hall.tiles.12",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(15),
            "Hall.tiles.13",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(16),
            "Hall.tiles.14",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(17),
            "Hall.tiles.15",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(18),
            "Hall.tiles.16",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(19),
            "Hall.tiles.17",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(20),
            "Hall.tiles.18",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(21),
            "Hall.tiles.19",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(22),
            "Hall.tiles.20",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(23),
            "Hall.tiles.21",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(24),
            "Hall.tiles.22",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(25),
            "Hall.tiles.23",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(26),
            "Hall.tiles.24",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(27),
            "Hall.tiles.25",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(28),
            "Hall.tiles.26",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(29),
            "Hall.tiles.27",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(30),
            "Hall.tiles.28",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(31),
            "Hall.tiles.29",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(32),
            "Hall.tiles.30",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(33),
            "Hall.tiles.31",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(34),
            "Hall.tiles.32",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Hall {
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
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::Proto3> for Hall {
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
pub struct HallTiles;
impl ::ridl_rt::contract::NestedMember for HallTiles {
    type Outer = Hall;
    type Iface = Widget;
    const INSTANCES: &'static [::ridl_rt::contract::InterfaceNo] = &[
        ::ridl_rt::contract::InterfaceNo(2),
        ::ridl_rt::contract::InterfaceNo(3),
        ::ridl_rt::contract::InterfaceNo(4),
        ::ridl_rt::contract::InterfaceNo(5),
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
        ::ridl_rt::contract::InterfaceNo(22),
        ::ridl_rt::contract::InterfaceNo(23),
        ::ridl_rt::contract::InterfaceNo(24),
        ::ridl_rt::contract::InterfaceNo(25),
        ::ridl_rt::contract::InterfaceNo(26),
        ::ridl_rt::contract::InterfaceNo(27),
        ::ridl_rt::contract::InterfaceNo(28),
        ::ridl_rt::contract::InterfaceNo(29),
        ::ridl_rt::contract::InterfaceNo(30),
        ::ridl_rt::contract::InterfaceNo(31),
        ::ridl_rt::contract::InterfaceNo(32),
        ::ridl_rt::contract::InterfaceNo(33),
        ::ridl_rt::contract::InterfaceNo(34),
    ];
}
/// Descriptor for interface `Pump`: its catalog, number, name and members, as `ridl_rt::contract::Interface`.
///
/// Its size table in FlatBuffers is `<Pump as Sizes<FlatBuffers>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
///
/// Its size table in proto3 is `<Pump as Sizes<Proto3>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
pub struct Pump;
impl ::ridl_rt::contract::Interface for Pump {
    const CATALOG: &'static ::ridl_rt::contract::CatalogRef = &::ridl_rt::contract::CatalogRef {
        name: "nested.streams",
        hash: ::ridl_rt::contract::CatalogHash([
            5, 222, 245, 27, 175, 184, 118, 180, 155, 133, 151, 232, 116, 80, 222, 162,
            97, 40, 159, 92, 194, 137, 111, 116, 194, 197, 100, 141, 211, 47, 150, 97,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            12, 121, 30, 15, 65, 5, 48, 4, 251, 92, 80, 41, 19, 50, 86, 133, 169, 105,
            64, 68, 203, 142, 166, 2, 146, 76, 177, 122, 196, 144, 126, 49,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(
        41,
    );
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Pump";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(1),
            kind: ::ridl_rt::contract::Kind::Query,
            name: "sum",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(1000000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "PumpSumParams",
                },
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Level",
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
            ordinal: ::ridl_rt::contract::Ordinal(2),
            kind: ::ridl_rt::contract::Kind::Query,
            name: "pipe",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(1000000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "PumpPipeParams",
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
                ::ridl_rt::contract::StreamInfo {
                    no: ::ridl_rt::contract::StreamNo(1),
                    form: ::ridl_rt::contract::StreamForm::Text,
                    element: "",
                },
            ],
        },
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Pump {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <PumpSumParams as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64
            + <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE as ::core::primitive::u64,
        <PumpPipeParams as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <PumpSumParams as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <PumpPipeParams as ::ridl_rt::payload::Payload<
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
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::Proto3> for Pump {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <PumpSumParams as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::Proto3,
        >>::MAX_SIZE as ::core::primitive::u64
            + <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE as ::core::primitive::u64,
        <PumpPipeParams as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::Proto3,
        >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <PumpSumParams as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <PumpPipeParams as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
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
pub struct PumpSum;
impl ::ridl_rt::contract::Interaction for PumpSum {
    type Iface = Pump;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Pump as ::ridl_rt::contract::Interface>::MEMBERS[0];
    const ROW: ::core::primitive::usize = 0;
}
impl ::ridl_rt::contract::Query for PumpSum {
    type Args = PumpSumParams;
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
pub struct PumpPipe;
impl ::ridl_rt::contract::Interaction for PumpPipe {
    type Iface = Pump;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Pump as ::ridl_rt::contract::Interface>::MEMBERS[1];
    const ROW: ::core::primitive::usize = 1;
}
impl ::ridl_rt::contract::Query for PumpPipe {
    type Args = PumpPipeParams;
    type Reply = ();
    fn require(_args: &Self::Args) -> ::core::result::Result<(), ()> {
        ::core::result::Result::Ok(())
    }
    fn ensure(_args: &Self::Args, _reply: &()) -> ::core::result::Result<(), ()> {
        Ok(())
    }
}
/// Descriptor for interface `Hub`: its catalog, number, name and members, as `ridl_rt::contract::Interface`.
///
/// Its size table in FlatBuffers is `<Hub as Sizes<FlatBuffers>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
///
/// Its size table in proto3 is `<Hub as Sizes<Proto3>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
pub struct Hub;
impl ::ridl_rt::contract::Interface for Hub {
    const CATALOG: &'static ::ridl_rt::contract::CatalogRef = &::ridl_rt::contract::CatalogRef {
        name: "nested.streams",
        hash: ::ridl_rt::contract::CatalogHash([
            5, 222, 245, 27, 175, 184, 118, 180, 155, 133, 151, 232, 116, 80, 222, 162,
            97, 40, 159, 92, 194, 137, 111, 116, 194, 197, 100, 141, 211, 47, 150, 97,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            25, 238, 60, 101, 22, 43, 206, 93, 198, 194, 199, 246, 84, 235, 144, 16, 107,
            198, 208, 95, 181, 254, 194, 48, 205, 252, 191, 122, 62, 26, 90, 143,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(
        35,
    );
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Hub";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[];
    const NESTED: &'static [::ridl_rt::contract::NestedInstance] = &[
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(36),
            "Hub.pumps.0",
            <Pump as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(37),
            "Hub.pumps.1",
            <Pump as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Hub {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Pump as ::ridl_rt::contract::Sizes<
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
            <Pump as ::ridl_rt::contract::Sizes<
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
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::Proto3> for Hub {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Pump as ::ridl_rt::contract::Sizes<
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
            <Pump as ::ridl_rt::contract::Sizes<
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
pub struct HubPumps;
impl ::ridl_rt::contract::NestedMember for HubPumps {
    type Outer = Hub;
    type Iface = Pump;
    const INSTANCES: &'static [::ridl_rt::contract::InterfaceNo] = &[
        ::ridl_rt::contract::InterfaceNo(36),
        ::ridl_rt::contract::InterfaceNo(37),
    ];
}
/// Descriptor for interface `Tap`: its catalog, number, name and members, as `ridl_rt::contract::Interface`.
///
/// Its size table in FlatBuffers is `<Tap as Sizes<FlatBuffers>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
///
/// Its size table in proto3 is `<Tap as Sizes<Proto3>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
pub struct Tap;
impl ::ridl_rt::contract::Interface for Tap {
    const CATALOG: &'static ::ridl_rt::contract::CatalogRef = &::ridl_rt::contract::CatalogRef {
        name: "nested.streams",
        hash: ::ridl_rt::contract::CatalogHash([
            5, 222, 245, 27, 175, 184, 118, 180, 155, 133, 151, 232, 116, 80, 222, 162,
            97, 40, 159, 92, 194, 137, 111, 116, 194, 197, 100, 141, 211, 47, 150, 97,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            151, 166, 118, 195, 179, 146, 162, 39, 129, 149, 214, 114, 88, 49, 193, 34,
            96, 129, 90, 13, 140, 127, 76, 253, 136, 38, 32, 96, 40, 24, 67, 83,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(
        48,
    );
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Tap";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(1),
            kind: ::ridl_rt::contract::Kind::Query,
            name: "tail",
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
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Tap {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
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
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::Proto3> for Tap {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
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
pub struct TapTail;
impl ::ridl_rt::contract::Interaction for TapTail {
    type Iface = Tap;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Tap as ::ridl_rt::contract::Interface>::MEMBERS[0];
    const ROW: ::core::primitive::usize = 0;
}
impl ::ridl_rt::contract::Query for TapTail {
    type Args = Level;
    type Reply = ();
    fn require(_args: &Self::Args) -> ::core::result::Result<(), ()> {
        ::core::result::Result::Ok(())
    }
    fn ensure(_args: &Self::Args, _reply: &()) -> ::core::result::Result<(), ()> {
        Ok(())
    }
}
/// Descriptor for interface `Spout`: its catalog, number, name and members, as `ridl_rt::contract::Interface`.
///
/// Its size table in FlatBuffers is `<Spout as Sizes<FlatBuffers>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
///
/// Its size table in proto3 is `<Spout as Sizes<Proto3>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
pub struct Spout;
impl ::ridl_rt::contract::Interface for Spout {
    const CATALOG: &'static ::ridl_rt::contract::CatalogRef = &::ridl_rt::contract::CatalogRef {
        name: "nested.streams",
        hash: ::ridl_rt::contract::CatalogHash([
            5, 222, 245, 27, 175, 184, 118, 180, 155, 133, 151, 232, 116, 80, 222, 162,
            97, 40, 159, 92, 194, 137, 111, 116, 194, 197, 100, 141, 211, 47, 150, 97,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            147, 49, 15, 6, 100, 204, 245, 252, 98, 138, 103, 70, 25, 233, 181, 101, 54,
            136, 101, 37, 128, 219, 229, 199, 123, 155, 185, 60, 150, 218, 222, 112,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(
        46,
    );
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Spout";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[];
    const NESTED: &'static [::ridl_rt::contract::NestedInstance] = &[
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(47),
            "Spout.tap",
            <Tap as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Spout {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Tap as ::ridl_rt::contract::Sizes<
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
            <Tap as ::ridl_rt::contract::Sizes<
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
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::Proto3> for Spout {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Tap as ::ridl_rt::contract::Sizes<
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
            <Tap as ::ridl_rt::contract::Sizes<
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
pub struct SpoutTap;
impl ::ridl_rt::contract::NestedMember for SpoutTap {
    type Outer = Spout;
    type Iface = Tap;
    const INSTANCES: &'static [::ridl_rt::contract::InterfaceNo] = &[
        ::ridl_rt::contract::InterfaceNo(47),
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
        name: "nested.streams",
        hash: ::ridl_rt::contract::CatalogHash([
            5, 222, 245, 27, 175, 184, 118, 180, 155, 133, 151, 232, 116, 80, 222, 162,
            97, 40, 159, 92, 194, 137, 111, 116, 194, 197, 100, 141, 211, 47, 150, 97,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            167, 237, 181, 233, 125, 57, 194, 0, 223, 77, 46, 166, 73, 67, 252, 20, 168,
            143, 125, 42, 92, 64, 218, 162, 213, 196, 249, 8, 67, 224, 179, 37,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(
        38,
    );
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Panel";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(1),
            kind: ::ridl_rt::contract::Kind::Query,
            name: "note",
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
    ];
    const NESTED: &'static [::ridl_rt::contract::NestedInstance] = &[
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(39),
            "Panel.widgets.0",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
        ::ridl_rt::contract::NestedInstance::new(
            ::ridl_rt::contract::InterfaceNo(40),
            "Panel.widgets.1",
            <Widget as ::ridl_rt::contract::Interface>::MEMBERS,
        ),
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Panel {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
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
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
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
pub struct PanelNote;
impl ::ridl_rt::contract::Interaction for PanelNote {
    type Iface = Panel;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Panel as ::ridl_rt::contract::Interface>::MEMBERS[0];
    const ROW: ::core::primitive::usize = 0;
}
impl ::ridl_rt::contract::Query for PanelNote {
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
pub struct PanelWidgets;
impl ::ridl_rt::contract::NestedMember for PanelWidgets {
    type Outer = Panel;
    type Iface = Widget;
    const INSTANCES: &'static [::ridl_rt::contract::InterfaceNo] = &[
        ::ridl_rt::contract::InterfaceNo(39),
        ::ridl_rt::contract::InterfaceNo(40),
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
                                            streams.put = Some(
                                                __ridl_boxed(|| ByteInputSlot {
                                                    claim: claim.id,
                                                    consumer: Provider::put(&mut *p, &__arg),
                                                    buffer: [0u8; 16128],
                                                    held: None,
                                                }),
                                            );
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
                                    Provider::set_level(&mut *p, &__arg);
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
                                        streams.history = Some(
                                            __ridl_boxed(|| StreamSlot {
                                                claim: claim.id,
                                                source: Provider::history(&mut *p, &__arg),
                                                buffer: <super::Reading as ::ridl_rt::payload::Payload<
                                                    H::Encoding,
                                                >>::BUFFER,
                                                held: None,
                                            }),
                                        );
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
                                        streams.raw = Some(
                                            __ridl_boxed(|| ByteStreamSlot {
                                                claim: claim.id,
                                                source: Provider::raw(&mut *p, &__arg),
                                                buffer: [0u8; 16128],
                                                held: None,
                                                len: 0,
                                                terminal: None,
                                            }),
                                        );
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
                                        streams.log = Some(
                                            __ridl_boxed(|| ByteStreamSlot {
                                                claim: claim.id,
                                                source: Provider::log(&mut *p, &__arg),
                                                buffer: [0u8; 16128],
                                                held: None,
                                                len: 0,
                                                terminal: None,
                                            }),
                                        );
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
    type __RidlSlot<S> = ::core::option::Option<::std::boxed::Box<S>>;
    #[inline(never)]
    fn __ridl_boxed<S>(make: impl ::core::ops::FnOnce() -> S) -> ::std::boxed::Box<S> {
        ::std::boxed::Box::new(make())
    }
    struct ByteInputSlot<C, B> {
        claim: ::ridl_rt::port::ClaimId,
        consumer: C,
        buffer: B,
        held: Option<(usize, usize)>,
    }
    fn drive_input_put<H, P>(
        h: &mut H,
        slot: &mut __RidlSlot<ByteInputSlot<P::Put, [u8; 16128]>>,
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
        slot: &mut __RidlSlot<ByteStreamSlot<S, N>>,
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
            pub(super) history: __RidlSlot<
                StreamSlot<P::History, ElementBuffer<H, super::super::Reading>>,
            >,
            pub(super) raw: __RidlSlot<ByteStreamSlot<P::Raw, 16128>>,
            pub(super) log: __RidlSlot<ByteStreamSlot<P::Log, 16128>>,
            pub(super) put: __RidlSlot<ByteInputSlot<P::Put, [u8; 16128]>>,
        }
    }
    use __ridl_streams::Streams;
    fn drive_stream<H, T, S>(
        h: &mut H,
        slot: &mut __RidlSlot<StreamSlot<S, ElementBuffer<H, T>>>,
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
    /// A named-element source uses Source::poll_next: each element is encoded and checked in a Payload buffer before transmission. Ready(None) ends it; Ready(Some(Err(Interrupted))) interrupts it. A byte or text source uses ByteSource::poll_read and fills a byte buffer without element encoding: Ready(Ok(0)) ends it and Ready(Err(Interrupted)) interrupts it. A partial buffer is pushed when the source is pending or ends. Text chunks preserve complete code points; invalid text or an incomplete code point at normal end is refused with Contract::InvalidValue and Rule::Utf8, after the valid prefix.
    ///
    /// An end settles the reply claim successfully; an interruption stops it with Transport::Interrupted. PushError::TooLarge stops it with Transport::Interrupted, and PushError::Failed ends the claim with the caller's outcome. The source is dropped when its stream ends or stops. The buffer of a stream is allocated when the stream starts and freed when the source is dropped. One stream runs per member; a concurrent call is settled Transport::Busy. Before driving a source, serve registers for the caller's forget and queries the claim. A reported forget drops the source without polling it and frees the member. On a runtime using the provided defaults, the next failed push detects the forget. Ready progress wakes serve for another poll; a pending source registers its own waker. Dropping serve interrupts every running stream and drops its source.
    ///
    /// # Parameter streams
    ///
    /// Commands and queries with one parameter stream return a Consumer for named elements or a ByteConsumer for bytes and text. Commands acknowledge delivery before driving the consumer. A plain query reply is computed after the upload ends; a duplex query drives the consumer and its named-element reply Source concurrently. Each member has one active slot, allocated when its upload starts and freed when the upload ends or its call stops; the slot of a duplex query, with its upload buffer, is freed when its reply stream ends or the call stops. Checked elements wait for readiness; a held element or byte suffix is offered before another pull. With nothing held, end and failure are delivered immediately, regardless of readiness. Terminal notifications occur once. Dropping serve interrupts unfinished uploads. Before driving an upload, serve queries the caller's forget. A query registers before querying; a command queries first, then registers and queries again only on NotForgotten. A forgotten query or abandoned command drops its consumer without polling it. A command forgotten after its parameter stream ended normally keeps consuming the queued chunks through End. ByteConsumer::poll_write must accept between one byte and the offered length for nonempty input; violating this contract panics.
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
                super::Client::slots(&self.inner, index)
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
                    super::Client::other(&self.inner),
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
                super::Client::tiles(&self.inner, index)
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
/// A hall of thirty-three widgets, one more than the budget of one poll of
/// `serve` for the streams of one instance, so that a budget shared by the
/// instances would leave the last one without a turn.
///
///The generated interaction face of interface `Hall`.
#[allow(clippy::module_inception)]
pub mod hall {
    #[track_caller]
    fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
        let expected = <super::Hall as ::ridl_rt::contract::Interface>::CATALOG;
        if *found != *expected {
            ::core::panic!(
                "the face of interface `Hall` was generated from catalog {:?}, but the port is attached to catalog {:?}",
                expected, found
            );
        }
    }
    ///The consumer face of interface `Hall`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, in scope through `prelude`.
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
        super::Hall: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        ///The number of instances of nested member `tiles`.
        pub const TILES: ::core::primitive::usize = 33;
        /// The tiles.
        ///
        ///Returns a view of instance `index` of nested member `tiles`, or `None` when `index` is `Self::TILES` or more. The view is the nested interface's client over this client's port, which it borrows for the length of each port call, and it reads, subscribes and calls under the instance's interface number. Several views may be open at the same time.
        pub fn tiles(
            &self,
            index: ::core::primitive::usize,
        ) -> ::core::option::Option<
            super::widget::Client<::ridl_rt::port::Borrowed<'_, P>>,
        > {
            const ROWS: [::core::primitive::usize; 33] = [
                0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20,
                21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32,
            ];
            if index >= Self::TILES {
                return ::core::option::Option::None;
            }
            let number = <super::Hall as ::ridl_rt::contract::Interface>::NESTED[ROWS[index]]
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
        super::Hall: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        type Port = P;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Hall as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Hall` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: P) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            Client {
                port: ::core::cell::RefCell::new(port),
                iface: <super::Hall as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::Hall: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        type Interface = super::Hall;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::Hall: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {}
    /// What an application implements to serve interface `Hall`'s calls.
    ///
    /// The calls of an instance of a nested member are served by the provider the member's accessor returns, which implements the nested interface's own `Provider`.
    pub trait Provider {
        ///The provider of the instances of nested member `tiles`.
        type Tiles: super::widget::Provider;
        /// The tiles.
        ///
        ///Returns the provider of instance `index` of nested member `tiles`, which serves the commands and queries of that instance. `serve` calls it only with an `index` below 33, the member's count.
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
        super::Hall: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        if buf.len()
            < <super::Hall as ::ridl_rt::contract::Sizes<H::Encoding>>::MAX_BUFFER_SIZE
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
                        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
                        19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32,
                    ]
                        .iter()
                        .position(|&row| {
                            <super::Hall as ::ridl_rt::contract::Interface>::NESTED[row]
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
            >>::Streams<H, P::Tiles>; 33],
        }
    }
    use __ridl_streams::Streams;
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > Streams<H, P>
    where
        super::Hall: ::ridl_rt::contract::Sizes<H::Encoding>,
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
        super::Hall: ::ridl_rt::contract::Sizes<H::Encoding>,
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
    /// Serves interface `Hall`'s commands and queries with `p`, over the handler port `h`, and returns the future that does the serving. `Handler::serve` is called with the interface's command and query ordinals when this function runs; a refusal is a future that is ready with `ProviderError::Serve`. Each poll of the future registers its interest in the interface's claims, then takes and settles the claims the handler has, at most 32 in one poll, so that one poll does not hold a single-threaded executor while callers keep sending. A poll that took 32 claims wakes the future's waker and is `Pending`, so the executor polls it again after other tasks have run; a poll that found no claim left before 32 is `Pending`, and wakes the future only when a stream it drives may have more to send or was started by that poll. Under `ridl_rt::task::noop_waker` that wake is discarded, so a frame loop that polls the future once per frame settles at most 32 claims per frame; a frame loop that polls with `ridl_rt::task::flag_waker` polls again while its flag was set, up to the loop's own limit of polls per frame. The future resolves only when the handler port fails, to `ProviderError::Claim`; every claim settled before the failure stays settled. `h` is held by value and `p` by `&mut` until the future is dropped.
    ///
    /// # Panics
    ///
    /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before `Handler::serve` is called. A program that must not panic makes the same comparison first, `h.catalog() == <Hall as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Hall` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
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
        super::Hall: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        check_catalog(::ridl_rt::port::Attached::catalog(&h));
        let state = match h
            .serve(
                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[0].number,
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[1]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[2]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[3]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[4]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[5]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[6]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[7]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[8]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[9]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[10]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[11]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[12]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[13]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[14]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[15]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[16]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[17]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[18]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[19]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[20]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[21]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[22]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[23]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[24]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[25]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[26]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[27]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[28]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[29]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[30]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[31]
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
                        <super::Hall as ::ridl_rt::contract::Interface>::NESTED[32]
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
            buf: <super::Hall as ::ridl_rt::contract::Sizes<H::Encoding>>::CLAIM_BUFFER,
            state,
            streams: Streams::new(),
        }
    }
    ///The future `serve` returns over interface `Hall`. It holds the handler, the provider, and the claim buffer of `<Hall as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the encoding the handler port carries. It never resolves to `Ok`, and polling it again after it resolved panics.
    #[must_use = "claims are served only while the future is polled"]
    pub struct Serve<
        'a,
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    >
    where
        super::Hall: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        handler: H,
        provider: &'a mut P,
        buf: <super::Hall as ::ridl_rt::contract::Sizes<H::Encoding>>::ClaimBuffer,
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
        super::Hall: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {}
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > ::core::future::Future for Serve<'_, H, P>
    where
        super::Hall: ::ridl_rt::contract::Sizes<H::Encoding>,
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
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[0]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[1]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[2]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[3]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[4]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[5]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[6]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[7]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[8]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[9]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[10]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[11]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[12]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[13]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[14]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[15]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[16]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[17]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[18]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[19]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[20]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[21]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[22]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[23]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[24]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[25]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[26]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[27]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[28]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[29]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[30]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[31]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hall as ::ridl_rt::contract::Interface>::NESTED[32]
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
        super::Hall: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        fn drop(&mut self) {
            self.streams.stop(&mut self.handler);
        }
    }
    pub(crate) mod __ridl_face {
        pub trait __RidlFace<E: ::ridl_rt::encoding::Encoding> {}
    }
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Hall
    where
        super::Hall: ::ridl_rt::contract::Sizes<E>,
    {}
    ///The traits a consumer of interface `Hall`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `with_timeout`, `set_timeout` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
        #[cfg(feature = "std")]
        pub use ::ridl_rt::face::Timeout;
    }
    ///The blocking face of interface `Hall`, under the crate's `std` feature: `Client`, and `serve` when the interface declares a command or a query, as `ridl_rt::task::block_on` over the async face's futures, each bounded by a timeout. What a call does is the future's; this module adds the thread's wait and the timeout.
    #[cfg(feature = "std")]
    pub mod blocking {
        fn __deadline_after(
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::option::Option<::std::time::Instant> {
            timeout.and_then(|timeout| ::std::time::Instant::now().checked_add(timeout))
        }
        ///The blocking consumer face of interface `Hall`: the async `Client` with a timeout, over the same ports. Every call is `ridl_rt::task::block_on` over the async call's future, so a call parks the calling thread until its outcome or this client's timeout. The port measures the bound of a sent call and ends the call with the expired outcome when it decides that the call is lost; a runtime that also wakes the waiter then ends a blocking call with no client timeout. `ridl-loopback` expires a call only when it is read and wakes nobody when its clock is advanced, so over it a call that no provider serves returns only at this client's timeout. The timeout is `None` until `with_timeout` or `set_timeout` sets it, and with none a call returns only with its outcome, or with the expired outcome of a port that decides the call is lost and wakes the waiter. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `with_timeout` and `set_timeout` are `ridl_rt::face::Timeout`'s, all in scope through the parent module's `prelude`.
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
            super::super::Hall: ::ridl_rt::contract::Sizes<P::Encoding>,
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
                super::Client::tiles(&self.inner, index)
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
            super::super::Hall: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            type Port = P;
            /// Binds the face to a port, with no timeout. The port is held by value: pass a handle, or a `&mut` borrow of one.
            ///
            /// # Panics
            ///
            /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::Client`'s `new`. A program that must not panic makes the same comparison first, `port.catalog() == <Hall as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Hall` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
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
            super::super::Hall: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            type Interface = super::super::Hall;
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::ConsumerFace for Client<P>
        where
            super::super::Hall: ::ridl_rt::contract::Sizes<P::Encoding>,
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
            super::super::Hall: ::ridl_rt::contract::Sizes<P::Encoding>,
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
        /// Serves interface `Hall`'s commands and queries with `p`, over the handler port `h`, on the calling thread, until the handler port fails or `timeout` passes: it is `block_on` over `serve`. A failure is returned as `serve`'s future resolves to it; the timeout is `Ok(())`, so a loop that also does other work can call this repeatedly. With `None` it returns only on a failure. `h` is dropped when this returns.
        ///
        /// # Panics
        ///
        /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::serve`. A program that must not panic makes the same comparison first, `h.catalog() == <Hall as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Hall` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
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
            super::super::Hall: ::ridl_rt::contract::Sizes<H::Encoding>,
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
/// A pump with a byte upload that has a plain reply, and an upload of text
/// whose reply is a stream of named elements.
///
///The generated interaction face of interface `Pump`.
#[allow(clippy::module_inception)]
pub mod pump {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct SumCorrelation(pub ::ridl_rt::port::Correlation);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct PipeCorrelation(pub ::ridl_rt::port::Correlation);
    #[track_caller]
    fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
        let expected = <super::Pump as ::ridl_rt::contract::Interface>::CATALOG;
        if *found != *expected {
            ::core::panic!(
                "the face of interface `Pump` was generated from catalog {:?}, but the port is attached to catalog {:?}",
                expected, found
            );
        }
    }
    ///The consumer face of interface `Pump`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, in scope through `prelude`.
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
        super::Pump: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        /// Sums the bytes.
        ///
        ///Sends the query and returns its reply future and upload sink. SendError::Busy waits for a free slot and sends on a later poll. This wait has no deadline until the sink's poll_end succeeds, when the reply deadline starts. Both values share this client; dropping an unfinished value cancels its call.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `data`
        pub fn sum(
            &mut self,
            args: super::PumpSumParams,
        ) -> (SumCall<'_, P>, SumSink<'_, P>) {
            let __arg = args;
            self.upload = UploadState::new();
            self.upload
                .reply_bound
                .set(
                    <super::PumpSum as ::ridl_rt::contract::Interaction>::MEMBER
                        .call_deadline(),
                );
            let mut pending = None;
            let sent = send_sum(&mut *self.port.borrow_mut(), self.iface, &__arg);
            match sent {
                Ok(c) => {
                    self.upload.correlation.set(Some(c.0));
                }
                Err(::ridl_rt::port::SendError::Busy) => pending = Some(__arg),
                Err(e) => {
                    self.upload.error.set(Some(::ridl_rt::error::ClientError::Send(e)));
                    self.upload.call_error.set(self.upload.error.get());
                }
            }
            (
                SumCall {
                    port: &self.port,
                    state: &self.upload,
                    iface: self.iface,
                    pending,
                    done: false,
                },
                SumSink {
                    port: &self.port,
                    state: &self.upload,
                },
            )
        }
        /// Pipes text to readings.
        ///
        ///Sends the query and returns its reply future and upload sink. SendError::Busy waits for a free slot and sends on a later poll. This wait has no deadline until the sink's poll_end succeeds, when the reply deadline starts. Both values share this client; dropping an unfinished value cancels its call.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `data`
        pub fn pipe(
            &mut self,
            args: super::PumpPipeParams,
        ) -> (PipeCall<'_, P>, PipeSink<'_, P>) {
            let __arg = args;
            self.upload = UploadState::new();
            self.upload
                .reply_bound
                .set(
                    <super::PumpPipe as ::ridl_rt::contract::Interaction>::MEMBER
                        .call_deadline(),
                );
            self.upload.reply_stream.set(true);
            let mut pending = None;
            let sent = send_pipe(&mut *self.port.borrow_mut(), self.iface, &__arg);
            match sent {
                Ok(c) => {
                    self.upload.correlation.set(Some(c.0));
                }
                Err(::ridl_rt::port::SendError::Busy) => pending = Some(__arg),
                Err(e) => {
                    self.upload.error.set(Some(::ridl_rt::error::ClientError::Send(e)));
                    self.upload.call_error.set(self.upload.error.get());
                }
            }
            (
                PipeCall {
                    port: &self.port,
                    state: &self.upload,
                    iface: self.iface,
                    pending,
                    buffer: <super::Reading as ::ridl_rt::payload::Payload<
                        P::Encoding,
                    >>::BUFFER,
                    done: false,
                },
                PipeSink {
                    port: &self.port,
                    state: &self.upload,
                },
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
        super::Pump: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Port = P;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Pump as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Pump` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: P) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            Client {
                port: ::core::cell::RefCell::new(port),
                upload: UploadState::new(),
                iface: <super::Pump as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::Pump: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Interface = super::Pump;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::Pump: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<P::Encoding>,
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
    ///The reply future of a query with an upload. The response deadline begins only when the sink successfully sends its end, and the sink hands it to the port with `Caller::expire_at`; the future resolves only to the outcome the port returns. For a query with a reply stream, a call that expired before its first element (the port's `Pull::Failed` with `Transport::Timeout`) resolves the future to `Err`, and any other failure resolves it to `Ok` with a stream that yields the error. Dropping an uncompleted future cancels the call.
    #[must_use]
    pub struct SumCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > {
        port: &'a ::core::cell::RefCell<P>,
        state: &'a UploadState,
        iface: ::ridl_rt::contract::InterfaceNo,
        pending: Option<super::PumpSumParams>,
        done: bool,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::core::marker::Unpin for SumCall<'_, P> {}
    impl<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > SumCall<'a, P>
    where
        super::Pump: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn fail(
            &mut self,
            error: ::ridl_rt::error::ClientError,
        ) -> ::core::task::Poll<Result<super::Level, ::ridl_rt::error::ClientError>> {
            self.pending = None;
            self.done = true;
            self.state.error.set(Some(error));
            self.state.reply_stream.set(false);
            self.state.forget(self.port);
            ::core::task::Poll::Ready(Err(error))
        }
    }
    impl<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for SumCall<'a, P>
    where
        super::Pump: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = Result<super::Level, ::ridl_rt::error::ClientError>;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            this.state.call_waker.take();
            assert!(! this.done, "query polled after completion");
            if let Some(e) = this.state.call_error.get() {
                return this.fail(e);
            }
            if this.state.forgotten.get() {
                return this
                    .fail(
                        this
                            .state
                            .error
                            .get()
                            .unwrap_or(
                                ::ridl_rt::error::ClientError::Call(
                                    ::ridl_rt::error::CallError::Transport(
                                        ::ridl_rt::error::Transport::Interrupted,
                                    ),
                                ),
                            ),
                    );
            }
            if let Some(arg) = this.pending.take() {
                this.port.borrow().wake_on(::ridl_rt::port::Interest::Slot, cx.waker());
                let sent = send_sum(&mut *this.port.borrow_mut(), this.iface, &arg);
                match sent {
                    Ok(c) => this.state.correlation.set(Some(c.0)),
                    Err(::ridl_rt::port::SendError::Busy) => this.pending = Some(arg),
                    Err(e) => return this.fail(::ridl_rt::error::ClientError::Send(e)),
                }
            }
            if let Some(correlation) = this.state.correlation.get() {
                this.port
                    .borrow()
                    .wake_on(
                        ::ridl_rt::port::Interest::Outcome(correlation),
                        cx.waker(),
                    );
                let response = poll_sum_reply(
                    &mut *this.port.borrow_mut(),
                    SumCorrelation(correlation),
                );
                match response {
                    Ok(Some(Ok(value))) => {
                        this.done = true;
                        this.state.ack.set(true);
                        this.state.forget(this.port);
                        return ::core::task::Poll::Ready(Ok(value));
                    }
                    Ok(Some(Err(e))) => {
                        return this.fail(::ridl_rt::error::ClientError::Call(e));
                    }
                    Err(e) => return this.fail(::ridl_rt::error::ClientError::Read(e)),
                    Ok(None) => {}
                }
            }
            this.state.call_waker.set(Some(cx.waker().clone()));
            ::core::task::Poll::Pending
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::core::ops::Drop for SumCall<'_, P> {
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
    ///The query's parameter sink. It shares the call's port and hands the reply deadline to the port after a successful end; the port decides when the call is lost. Dropping an unfinished sink cancels the upload and resolves the call with the sink's recorded error, or Transport::Interrupted when no error is recorded. An ended sink preserves the pending reply.
    pub struct SumSink<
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
    > SumSink<'_, P>
    where
        super::Pump: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<P::Encoding>,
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
    > ::core::ops::Drop for SumSink<'_, P> {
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
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum StreamState {
        First(usize),
        Open,
        Refused(::ridl_rt::error::CallError),
        Stopped,
        Done,
    }
    ///The reply future of a query with an upload. The response deadline begins only when the sink successfully sends its end, and the sink hands it to the port with `Caller::expire_at`; the future resolves only to the outcome the port returns. For a query with a reply stream, a call that expired before its first element (the port's `Pull::Failed` with `Transport::Timeout`) resolves the future to `Err`, and any other failure resolves it to `Ok` with a stream that yields the error. Dropping an uncompleted future cancels the call.
    #[must_use]
    pub struct PipeCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    >
    where
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        port: &'a ::core::cell::RefCell<P>,
        state: &'a UploadState,
        iface: ::ridl_rt::contract::InterfaceNo,
        pending: Option<super::PumpPipeParams>,
        done: bool,
        buffer: <super::Reading as ::ridl_rt::payload::Payload<P::Encoding>>::Buffer,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::core::marker::Unpin for PipeCall<'_, P>
    where
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {}
    impl<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > PipeCall<'a, P>
    where
        super::Pump: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn fail(
            &mut self,
            error: ::ridl_rt::error::ClientError,
        ) -> ::core::task::Poll<
            Result<PipeStream<'a, P>, ::ridl_rt::error::ClientError>,
        > {
            self.pending = None;
            self.done = true;
            self.state.error.set(Some(error));
            self.state.reply_stream.set(false);
            self.state.forget(self.port);
            ::core::task::Poll::Ready(Err(error))
        }
    }
    impl<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for PipeCall<'a, P>
    where
        super::Pump: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = Result<PipeStream<'a, P>, ::ridl_rt::error::ClientError>;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            this.state.call_waker.take();
            assert!(! this.done, "query polled after completion");
            if let Some(e) = this.state.call_error.get() {
                return this.fail(e);
            }
            if this.state.forgotten.get() {
                return this
                    .fail(
                        this
                            .state
                            .error
                            .get()
                            .unwrap_or(
                                ::ridl_rt::error::ClientError::Call(
                                    ::ridl_rt::error::CallError::Transport(
                                        ::ridl_rt::error::Transport::Interrupted,
                                    ),
                                ),
                            ),
                    );
            }
            if let Some(arg) = this.pending.take() {
                this.port.borrow().wake_on(::ridl_rt::port::Interest::Slot, cx.waker());
                let sent = send_pipe(&mut *this.port.borrow_mut(), this.iface, &arg);
                match sent {
                    Ok(c) => this.state.correlation.set(Some(c.0)),
                    Err(::ridl_rt::port::SendError::Busy) => this.pending = Some(arg),
                    Err(e) => return this.fail(::ridl_rt::error::ClientError::Send(e)),
                }
            }
            if let Some(correlation) = this.state.correlation.get() {
                this.port
                    .borrow()
                    .wake_on(
                        ::ridl_rt::port::Interest::Stream(
                            correlation,
                            ::ridl_rt::port::REPLY_STREAM,
                        ),
                        cx.waker(),
                    );
                let c = correlation;
                let result = this
                    .port
                    .borrow_mut()
                    .pull(
                        c,
                        ::ridl_rt::port::REPLY_STREAM,
                        ::core::convert::AsMut::as_mut(&mut this.buffer),
                    );
                match result {
                    Ok(::ridl_rt::port::Pull::Pending) => {}
                    Ok(
                        ::ridl_rt::port::Pull::Failed(
                            e @ ::ridl_rt::error::CallError::Transport(
                                ::ridl_rt::error::Transport::Timeout,
                            ),
                        ),
                    ) => return this.fail(::ridl_rt::error::ClientError::Call(e)),
                    Ok(pull) => {
                        let state = match pull {
                            ::ridl_rt::port::Pull::Chunk(n) => StreamState::First(n),
                            ::ridl_rt::port::Pull::End => StreamState::Done,
                            ::ridl_rt::port::Pull::Failed(e) => {
                                this.state
                                    .error
                                    .set(Some(::ridl_rt::error::ClientError::Call(e)));
                                StreamState::Refused(e)
                            }
                            _ => unreachable!(),
                        };
                        this.done = true;
                        this.state.ack.set(true);
                        return ::core::task::Poll::Ready(
                            Ok(PipeStream {
                                port: this.port,
                                shared: this.state,
                                correlation: c,
                                buffer: ::core::mem::replace(
                                    &mut this.buffer,
                                    <super::Reading as ::ridl_rt::payload::Payload<
                                        P::Encoding,
                                    >>::BUFFER,
                                ),
                                state,
                            }),
                        );
                    }
                    Err(e) => return this.fail(::ridl_rt::error::ClientError::Read(e)),
                }
            }
            this.state.call_waker.set(Some(cx.waker().clone()));
            ::core::task::Poll::Pending
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::core::ops::Drop for PipeCall<'_, P>
    where
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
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
    ///The query's reply stream, sharing its port and cleanup state with the upload sink. Each chunk is checked before decoding; an error is yielded once. Dropping it cancels the call.
    pub struct PipeStream<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    >
    where
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        port: &'a ::core::cell::RefCell<P>,
        shared: &'a UploadState,
        correlation: ::ridl_rt::port::Correlation,
        buffer: <super::Reading as ::ridl_rt::payload::Payload<P::Encoding>>::Buffer,
        state: StreamState,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > PipeStream<'_, P>
    where
        super::Pump: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        ///Pulls one checked reply element, or its terminal outcome. The upload can remain open while replies arrive.
        pub fn poll_next(
            &mut self,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<
            Option<Result<super::Reading, ::ridl_rt::error::ClientError>>,
        > {
            self.shared.call_waker.take();
            let n = match self.state {
                StreamState::Done | StreamState::Stopped => {
                    self.shared.reply_stream.set(false);
                    self.shared.forget(self.port);
                    return ::core::task::Poll::Ready(None);
                }
                StreamState::Refused(e) => {
                    self.shared.error.set(Some(::ridl_rt::error::ClientError::Call(e)));
                    self.state = StreamState::Stopped;
                    return ::core::task::Poll::Ready(
                        Some(Err(::ridl_rt::error::ClientError::Call(e))),
                    );
                }
                StreamState::First(n) => {
                    self.state = StreamState::Open;
                    n
                }
                StreamState::Open => {
                    if self.shared.forgotten.get() {
                        let e = self
                            .shared
                            .error
                            .get()
                            .unwrap_or(
                                ::ridl_rt::error::ClientError::Call(
                                    ::ridl_rt::error::CallError::Transport(
                                        ::ridl_rt::error::Transport::Interrupted,
                                    ),
                                ),
                            );
                        self.state = StreamState::Stopped;
                        return ::core::task::Poll::Ready(Some(Err(e)));
                    }
                    self.port
                        .borrow()
                        .wake_on(
                            ::ridl_rt::port::Interest::Stream(
                                self.correlation,
                                ::ridl_rt::port::REPLY_STREAM,
                            ),
                            cx.waker(),
                        );
                    let result = self
                        .port
                        .borrow_mut()
                        .pull(
                            self.correlation,
                            ::ridl_rt::port::REPLY_STREAM,
                            ::core::convert::AsMut::as_mut(&mut self.buffer),
                        );
                    match result {
                        Ok(::ridl_rt::port::Pull::Pending) => {
                            self.shared.call_waker.set(Some(cx.waker().clone()));
                            return ::core::task::Poll::Pending;
                        }
                        Ok(::ridl_rt::port::Pull::Chunk(n)) => n,
                        Ok(::ridl_rt::port::Pull::End) => {
                            self.state = StreamState::Done;
                            self.shared.reply_stream.set(false);
                            self.shared.forget(self.port);
                            return ::core::task::Poll::Ready(None);
                        }
                        Ok(::ridl_rt::port::Pull::Failed(e)) => {
                            self.shared
                                .error
                                .set(Some(::ridl_rt::error::ClientError::Call(e)));
                            self.state = StreamState::Stopped;
                            return ::core::task::Poll::Ready(
                                Some(Err(::ridl_rt::error::ClientError::Call(e))),
                            );
                        }
                        Err(e) => {
                            self.shared
                                .error
                                .set(Some(::ridl_rt::error::ClientError::Read(e)));
                            self.state = StreamState::Stopped;
                            return ::core::task::Poll::Ready(
                                Some(Err(::ridl_rt::error::ClientError::Read(e))),
                            );
                        }
                    }
                }
            };
            let bytes = &::core::convert::AsRef::<[u8]>::as_ref(&self.buffer)[..n];
            let result = match ::ridl_rt::payload::Ref::<
                super::Reading,
                P::Encoding,
            >::verify(bytes) {
                Ok(value) => Ok(value.decode()),
                Err(::ridl_rt::payload::VerifyError::Contract(v)) => {
                    Err(
                        ::ridl_rt::error::CallError::Contract(
                            ::ridl_rt::error::Contract::InvalidValue(v),
                        ),
                    )
                }
                _ => {
                    Err(
                        ::ridl_rt::error::CallError::Transport(
                            ::ridl_rt::error::Transport::Corrupt,
                        ),
                    )
                }
            };
            match result {
                Ok(value) => ::core::task::Poll::Ready(Some(Ok(value))),
                Err(e) => {
                    self.shared.error.set(Some(::ridl_rt::error::ClientError::Call(e)));
                    let _ = self
                        .port
                        .borrow_mut()
                        .abort(self.correlation, ::ridl_rt::port::REPLY_STREAM, e);
                    self.state = StreamState::Stopped;
                    ::core::task::Poll::Ready(
                        Some(Err(::ridl_rt::error::ClientError::Call(e))),
                    )
                }
            }
        }
        ///Waits for the next reply element or terminal outcome.
        pub async fn next(
            &mut self,
        ) -> Option<Result<super::Reading, ::ridl_rt::error::ClientError>> {
            ::core::future::poll_fn(|cx| self.poll_next(cx)).await
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamCaller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::core::ops::Drop for PipeStream<'_, P>
    where
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn drop(&mut self) {
            if !self.shared.ended.get() && self.shared.error.get().is_none() {
                self.shared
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
            }
            self.shared.reply_stream.set(false);
            self.shared.forget(self.port);
        }
    }
    ///The query's parameter sink. It shares the call's port and hands the reply deadline to the port after a successful end; the port decides when the call is lost. Dropping a sink that has not ended cancels the whole call, even while the reply stream is alive. An unresolved call returns the sink's recorded error, or Transport::Interrupted when no error is recorded. Dropping an ended sink does not forget the call: the reply side forgets it when the reply finishes or the reply value is dropped.
    pub struct PipeSink<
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
    > PipeSink<'_, P>
    where
        super::Pump: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        ///The maximum chunk length in bytes.
        pub const LIMIT: usize = 16128;
        ///Offers a chunk up to LIMIT. Empty input returns zero without a port call. Pending input registers the stream wake interest before trying the push.
        pub fn poll_write_str(
            &mut self,
            cx: &mut ::core::task::Context<'_>,
            input: &str,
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
            let mut n = input.len().min(Self::LIMIT);
            while !input.is_char_boundary(n) {
                n -= 1;
            }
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
                .push(c, ::ridl_rt::contract::StreamNo(1), &input.as_bytes()[..n]);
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
        pub async fn write_str(
            &mut self,
            input: &str,
        ) -> Result<usize, ::ridl_rt::error::ClientError> {
            ::core::future::poll_fn(|cx| self.poll_write_str(cx, input)).await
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
    > ::core::ops::Drop for PipeSink<'_, P> {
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
    pub(crate) fn send_sum<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        args: &super::PumpSumParams,
    ) -> ::core::result::Result<SumCorrelation, ::ridl_rt::port::SendError>
    where
        super::Pump: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = args;
        <super::PumpSum as ::ridl_rt::contract::Query>::require(__arg)
            .map_err(|()| {
                ::ridl_rt::port::SendError::Contract(
                    ::ridl_rt::error::Contract::PreconditionFailed,
                )
            })?;
        let mut __buf = <super::PumpSumParams as ::ridl_rt::payload::Payload<
            P::Encoding,
        >>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let bytes = match ::ridl_rt::payload::Ref::<
            super::PumpSumParams,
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
                    "encoding `PumpSumParams` needs {} bytes and the argument buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                    needed, available
                )
            }
            Err(_) => unreachable!("encoding `PumpSumParams` failed"),
        };
        __port
            .query(
                __iface,
                ::ridl_rt::contract::Ordinal(1u32),
                bytes,
                ::core::option::Option::None,
            )
            .map(SumCorrelation)
    }
    pub(crate) fn poll_sum_reply<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        port: &mut P,
        correlation: SumCorrelation,
    ) -> ::core::result::Result<
        ::core::option::Option<
            ::core::result::Result<super::Level, ::ridl_rt::error::CallError>,
        >,
        ::ridl_rt::port::ReadError,
    >
    where
        super::Pump: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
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
    pub(crate) fn send_pipe<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        args: &super::PumpPipeParams,
    ) -> ::core::result::Result<PipeCorrelation, ::ridl_rt::port::SendError>
    where
        super::Pump: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = args;
        <super::PumpPipe as ::ridl_rt::contract::Query>::require(__arg)
            .map_err(|()| {
                ::ridl_rt::port::SendError::Contract(
                    ::ridl_rt::error::Contract::PreconditionFailed,
                )
            })?;
        let mut __buf = <super::PumpPipeParams as ::ridl_rt::payload::Payload<
            P::Encoding,
        >>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let bytes = match ::ridl_rt::payload::Ref::<
            super::PumpPipeParams,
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
                    "encoding `PumpPipeParams` needs {} bytes and the argument buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                    needed, available
                )
            }
            Err(_) => unreachable!("encoding `PumpPipeParams` failed"),
        };
        __port
            .query(
                __iface,
                ::ridl_rt::contract::Ordinal(2u32),
                bytes,
                ::core::option::Option::None,
            )
            .map(PipeCorrelation)
    }
    /// What an application implements to serve interface `Pump`'s calls.
    ///
    /// An argument is taken by reference because `serve` reads it again when it evaluates a query's `ensure` clauses.
    pub trait Provider {
        ///The consumer of the query's upload.
        type Sum: ::ridl_rt::face::ByteConsumer;
        ///Starts consuming the upload after argument validation.
        fn sum(&mut self, args: &super::PumpSumParams) -> Self::Sum;
        ///Computes the reply after the consumer has received its end. The query's ensure clauses are checked before settlement.
        fn sum_reply(&mut self, upload: Self::Sum) -> super::Level;
        ///The value that consumes the upload and produces the reply concurrently.
        type Pipe: ::ridl_rt::face::ByteConsumer
            + ::ridl_rt::face::Source<Item = super::Reading>;
        ///Starts the upload consumer and reply source after argument validation.
        fn pipe(&mut self, args: &super::PumpPipeParams) -> Self::Pipe;
    }
    impl<H, P> Streams<H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler,
        P: Provider,
        super::Pump: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<H::Encoding>,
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
                ::ridl_rt::contract::Ordinal(1u32) => {
                    match match ::ridl_rt::payload::Ref::<
                        super::PumpSumParams,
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
                            match <super::PumpSum as ::ridl_rt::contract::Query>::require(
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
                                    if streams.sum.is_some() {
                                        h.settle(
                                            claim.id,
                                            Err(
                                                ::ridl_rt::error::CallError::Transport(
                                                    ::ridl_rt::error::Transport::Busy,
                                                ),
                                            ),
                                        )
                                    } else {
                                        streams.sum = Some(
                                            __ridl_boxed(|| __RidlSumUpload {
                                                claim: claim.id,
                                                buffer: [0u8; 16128],
                                                held: None,
                                                consumer: Provider::sum(&mut *p, &__arg),
                                                args: __arg,
                                                __port: ::core::marker::PhantomData,
                                            }),
                                        );
                                        streams.__started = true;
                                        Ok(())
                                    }
                                }
                            }
                        }
                    }
                }
                ::ridl_rt::contract::Ordinal(2u32) => {
                    match match ::ridl_rt::payload::Ref::<
                        super::PumpPipeParams,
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
                            match <super::PumpPipe as ::ridl_rt::contract::Query>::require(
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
                                    if streams.pipe.is_some() {
                                        h.settle(
                                            claim.id,
                                            Err(
                                                ::ridl_rt::error::CallError::Transport(
                                                    ::ridl_rt::error::Transport::Busy,
                                                ),
                                            ),
                                        )
                                    } else {
                                        streams.pipe = Some(
                                            __ridl_boxed(|| __RidlPipeUpload {
                                                claim: claim.id,
                                                buffer: [0u8; 16128],
                                                held: None,
                                                reply: Some(
                                                    __ridl_boxed(|| StreamSlot {
                                                        claim: claim.id,
                                                        source: __RidlPipeSource {
                                                            inner: Provider::pipe(&mut *p, &__arg),
                                                            input_done: false,
                                                        },
                                                        buffer: <super::Reading as ::ridl_rt::payload::Payload<
                                                            H::Encoding,
                                                        >>::BUFFER,
                                                        held: None,
                                                    }),
                                                ),
                                                __port: ::core::marker::PhantomData,
                                            }),
                                        );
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
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler,
        P: Provider,
        super::Pump: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        if buf.len()
            < <super::Pump as ::ridl_rt::contract::Sizes<H::Encoding>>::MAX_BUFFER_SIZE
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
                        != <super::Pump as ::ridl_rt::contract::Interface>::NUMBER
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
    type __RidlSlot<S> = ::core::option::Option<::std::boxed::Box<S>>;
    #[inline(never)]
    fn __ridl_boxed<S>(make: impl ::core::ops::FnOnce() -> S) -> ::std::boxed::Box<S> {
        ::std::boxed::Box::new(make())
    }
    enum __RidlUploadStep {
        Pending,
        Progress,
        End,
        Failed(::ridl_rt::error::CallError),
        Budget,
    }
    struct __RidlPipeSource<
        C: ::ridl_rt::face::ByteConsumer + ::ridl_rt::face::Source<Item = super::Reading>,
    > {
        inner: C,
        input_done: bool,
    }
    impl<
        C: ::ridl_rt::face::ByteConsumer + ::ridl_rt::face::Source<Item = super::Reading>,
    > ::ridl_rt::face::Source for __RidlPipeSource<C> {
        type Item = super::Reading;
        fn poll_next(
            &mut self,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<
            Option<Result<Self::Item, ::ridl_rt::face::Interrupted>>,
        > {
            ::ridl_rt::face::Source::poll_next(&mut self.inner, cx)
        }
    }
    impl<
        C: ::ridl_rt::face::ByteConsumer + ::ridl_rt::face::Source<Item = super::Reading>,
    > ::core::ops::Drop for __RidlPipeSource<C> {
        fn drop(&mut self) {
            if !self.input_done {
                ::ridl_rt::face::ByteConsumer::failed(
                    &mut self.inner,
                    ::ridl_rt::error::CallError::Transport(
                        ::ridl_rt::error::Transport::Interrupted,
                    ),
                );
            }
        }
    }
    type __RidlPipeReply<H, P> = StreamSlot<
        __RidlPipeSource<<P as Provider>::Pipe>,
        ElementBuffer<H, super::Reading>,
    >;
    struct __RidlPipeUpload<H: ::ridl_rt::port::Encoded, P: Provider>
    where
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        claim: ::ridl_rt::port::ClaimId,
        buffer: [u8; 16128],
        held: Option<(usize, usize)>,
        reply: __RidlSlot<__RidlPipeReply<H, P>>,
        __port: ::core::marker::PhantomData<H>,
    }
    fn step_upload_pipe<H, P>(
        h: &mut H,
        stream: &mut __RidlPipeUpload<H, P>,
        cx: &mut ::core::task::Context<'_>,
        budget: &mut usize,
    ) -> __RidlUploadStep
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamHandler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        if *budget == 0 {
            return __RidlUploadStep::Budget;
        }
        *budget -= 1;
        if let Some((start, end)) = stream.held {
            if start < end {
                return match ::ridl_rt::face::ByteConsumer::poll_write(
                    &mut stream.reply.as_mut().expect("active reply").source.inner,
                    cx,
                    &stream.buffer[start..end],
                ) {
                    ::core::task::Poll::Pending => __RidlUploadStep::Pending,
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
                        __RidlUploadStep::Progress
                    }
                };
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
            Ok(::ridl_rt::port::Pull::Pending) => __RidlUploadStep::Pending,
            Ok(::ridl_rt::port::Pull::End) => __RidlUploadStep::End,
            Ok(::ridl_rt::port::Pull::Failed(e)) => __RidlUploadStep::Failed(e),
            Ok(::ridl_rt::port::Pull::Chunk(n)) => {
                if ::core::str::from_utf8(&stream.buffer[..n]).is_err() {
                    return __RidlUploadStep::Failed(
                        ::ridl_rt::error::CallError::Contract(
                            ::ridl_rt::error::Contract::InvalidValue(::ridl_rt::payload::Violation {
                                type_name: Some("string"),
                                rule: ::ridl_rt::payload::Rule::Utf8,
                            }),
                        ),
                    );
                }
                stream.held = Some((0, n));
                __RidlUploadStep::Progress
            }
            Err(_) => {
                __RidlUploadStep::Failed(
                    ::ridl_rt::error::CallError::Transport(
                        ::ridl_rt::error::Transport::Corrupt,
                    ),
                )
            }
        }
    }
    fn drive_input_pipe<H, P>(
        h: &mut H,
        _p: &mut P,
        slot: &mut __RidlSlot<__RidlPipeUpload<H, P>>,
        cx: &mut ::core::task::Context<'_>,
        budget: &mut usize,
    ) -> bool
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamHandler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        let Some(mut stream) = slot.take() else {
            return false;
        };
        h.wake_on_claim_forget(stream.claim, cx.waker());
        if h.claim_forget(stream.claim) != ::ridl_rt::port::ClaimForget::NotForgotten {
            let e = ::ridl_rt::error::CallError::Transport(
                ::ridl_rt::error::Transport::Interrupted,
            );
            if !stream.reply.as_ref().expect("active reply").source.input_done {
                stream.reply.as_mut().expect("active reply").source.input_done = true;
                let _ = h.abort_claim(stream.claim, ::ridl_rt::contract::StreamNo(1), e);
                ::ridl_rt::face::ByteConsumer::failed(
                    &mut stream.reply.as_mut().expect("active reply").source.inner,
                    e,
                );
                let _ = h.settle(stream.claim, Err(e));
                return false;
            }
            let _ = h.abort_claim(stream.claim, ::ridl_rt::contract::StreamNo(1), e);
            let _ = h.settle(stream.claim, Err(e));
            return false;
        }
        let step = if stream.reply.as_ref().expect("active reply").source.input_done {
            __RidlUploadStep::Pending
        } else {
            step_upload_pipe(h, &mut stream, cx, budget)
        };
        let again = match step {
            __RidlUploadStep::End => {
                ::ridl_rt::face::ByteConsumer::end(
                    &mut stream.reply.as_mut().expect("active reply").source.inner,
                );
                stream.reply.as_mut().expect("active reply").source.input_done = true;
                true
            }
            __RidlUploadStep::Failed(e) => {
                stream.reply.as_mut().expect("active reply").source.input_done = true;
                let _ = h.abort_claim(stream.claim, ::ridl_rt::contract::StreamNo(1), e);
                ::ridl_rt::face::ByteConsumer::failed(
                    &mut stream.reply.as_mut().expect("active reply").source.inner,
                    e,
                );
                let _ = h.settle(stream.claim, Err(e));
                return false;
            }
            __RidlUploadStep::Progress | __RidlUploadStep::Budget => true,
            __RidlUploadStep::Pending => false,
        };
        let output_again = drive_stream::<
            H,
            super::Reading,
            __RidlPipeSource<P::Pipe>,
        >(h, &mut stream.reply, cx, budget);
        if stream.reply.is_some() {
            *slot = Some(stream);
            again || output_again
        } else {
            false
        }
    }
    struct __RidlSumUpload<H: ::ridl_rt::port::Encoded, P: Provider> {
        claim: ::ridl_rt::port::ClaimId,
        buffer: [u8; 16128],
        held: Option<(usize, usize)>,
        consumer: P::Sum,
        args: super::PumpSumParams,
        __port: ::core::marker::PhantomData<H>,
    }
    fn step_upload_sum<H, P>(
        h: &mut H,
        stream: &mut __RidlSumUpload<H, P>,
        cx: &mut ::core::task::Context<'_>,
        budget: &mut usize,
    ) -> __RidlUploadStep
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamHandler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    {
        if *budget == 0 {
            return __RidlUploadStep::Budget;
        }
        *budget -= 1;
        if let Some((start, end)) = stream.held {
            if start < end {
                return match ::ridl_rt::face::ByteConsumer::poll_write(
                    &mut stream.consumer,
                    cx,
                    &stream.buffer[start..end],
                ) {
                    ::core::task::Poll::Pending => __RidlUploadStep::Pending,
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
                        __RidlUploadStep::Progress
                    }
                };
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
            Ok(::ridl_rt::port::Pull::Pending) => __RidlUploadStep::Pending,
            Ok(::ridl_rt::port::Pull::End) => __RidlUploadStep::End,
            Ok(::ridl_rt::port::Pull::Failed(e)) => __RidlUploadStep::Failed(e),
            Ok(::ridl_rt::port::Pull::Chunk(n)) => {
                stream.held = Some((0, n));
                __RidlUploadStep::Progress
            }
            Err(_) => {
                __RidlUploadStep::Failed(
                    ::ridl_rt::error::CallError::Transport(
                        ::ridl_rt::error::Transport::Corrupt,
                    ),
                )
            }
        }
    }
    fn drive_input_sum<H, P>(
        h: &mut H,
        p: &mut P,
        slot: &mut __RidlSlot<__RidlSumUpload<H, P>>,
        cx: &mut ::core::task::Context<'_>,
        budget: &mut usize,
    ) -> bool
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::StreamHandler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        let Some(mut stream) = slot.take() else {
            return false;
        };
        h.wake_on_claim_forget(stream.claim, cx.waker());
        if h.claim_forget(stream.claim) != ::ridl_rt::port::ClaimForget::NotForgotten {
            let e = ::ridl_rt::error::CallError::Transport(
                ::ridl_rt::error::Transport::Interrupted,
            );
            return {
                let _ = h.abort_claim(stream.claim, ::ridl_rt::contract::StreamNo(1), e);
                ::ridl_rt::face::ByteConsumer::failed(&mut stream.consumer, e);
                let _ = h.settle(stream.claim, Err(e));
                false
            };
        }
        match step_upload_sum(h, &mut stream, cx, budget) {
            __RidlUploadStep::Pending => {
                *slot = Some(stream);
                false
            }
            __RidlUploadStep::Progress | __RidlUploadStep::Budget => {
                *slot = Some(stream);
                true
            }
            __RidlUploadStep::Failed(e) => {
                let _ = h.abort_claim(stream.claim, ::ridl_rt::contract::StreamNo(1), e);
                ::ridl_rt::face::ByteConsumer::failed(&mut stream.consumer, e);
                let _ = h.settle(stream.claim, Err(e));
                false
            }
            __RidlUploadStep::End => {
                ::ridl_rt::face::ByteConsumer::end(&mut stream.consumer);
                let reply = Provider::sum_reply(&mut *p, stream.consumer);
                let mut __buf = <super::Level as ::ridl_rt::payload::Payload<
                    H::Encoding,
                >>::BUFFER;
                let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
                    &mut __buf,
                );
                let _ = match <super::PumpSum as ::ridl_rt::contract::Query>::ensure(
                    &stream.args,
                    &reply,
                ) {
                    Ok(()) => {
                        match ::ridl_rt::payload::Ref::<
                            super::Level,
                            H::Encoding,
                        >::encode(&reply, buf) {
                            Ok(encoded) => {
                                let bytes = encoded.bytes();
                                match h.settle(stream.claim, Ok(bytes)) {
                                    Err(::ridl_rt::port::SettleError::TooLarge { .. }) => {
                                        h.settle(
                                            stream.claim,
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
                                    stream.claim,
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
                                    "encoding `Level` needs {} bytes and the reply buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                                    needed, available
                                )
                            }
                            Err(_) => unreachable!("encoding `Level` failed"),
                        }
                    }
                    Err(()) => {
                        h.settle(
                            stream.claim,
                            Err(
                                ::ridl_rt::error::CallError::Contract(
                                    ::ridl_rt::error::Contract::ContractBroken,
                                ),
                            ),
                        )
                    }
                };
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
            pub(super) pipe: __RidlSlot<__RidlPipeUpload<H, P>>,
            pub(super) sum: __RidlSlot<__RidlSumUpload<H, P>>,
        }
    }
    use __ridl_streams::Streams;
    fn drive_stream<H, T, S>(
        h: &mut H,
        slot: &mut __RidlSlot<StreamSlot<S, ElementBuffer<H, T>>>,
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
        super::Pump: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        pub(crate) fn new() -> Self {
            Streams {
                __started: false,
                __port: ::core::marker::PhantomData,
                pipe: None,
                sum: None,
            }
        }
        pub(crate) fn take_started(&mut self) -> bool {
            ::core::mem::take(&mut self.__started)
        }
        pub(crate) fn stop(&mut self, h: &mut H) {
            if let Some(stream) = self.pipe.take() {
                let _ = h
                    .abort_claim(
                        stream.claim,
                        ::ridl_rt::contract::StreamNo(1),
                        ::ridl_rt::error::CallError::Transport(
                            ::ridl_rt::error::Transport::Interrupted,
                        ),
                    );
                let _ = h
                    .abort_claim(
                        stream.claim,
                        ::ridl_rt::port::REPLY_STREAM,
                        ::ridl_rt::error::CallError::Transport(
                            ::ridl_rt::error::Transport::Interrupted,
                        ),
                    );
            }
            if let Some(mut stream) = self.sum.take() {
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
                let _ = h
                    .settle(
                        stream.claim,
                        Err(
                            ::ridl_rt::error::CallError::Transport(
                                ::ridl_rt::error::Transport::Interrupted,
                            ),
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
        super::Pump: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        pub(crate) fn drive(
            &mut self,
            h: &mut H,
            p: &mut P,
            cx: &mut ::core::task::Context<'_>,
            budget: &mut usize,
        ) -> bool {
            let mut again = false;
            again |= drive_input_pipe::<H, P>(h, &mut *p, &mut self.pipe, cx, budget);
            again |= drive_input_sum::<H, P>(h, &mut *p, &mut self.sum, cx, budget);
            again
        }
    }
    /// Serves interface `Pump`'s commands and queries with `p`, over the handler port `h`, and returns the future that does the serving. `Handler::serve` is called with the interface's command and query ordinals when this function runs; a refusal is a future that is ready with `ProviderError::Serve`. Each poll of the future registers its interest in the interface's claims, then takes and settles the claims the handler has, at most 32 in one poll, so that one poll does not hold a single-threaded executor while callers keep sending. A poll that took 32 claims wakes the future's waker and is `Pending`, so the executor polls it again after other tasks have run; a poll that found no claim left before 32 is `Pending` without waking it. Under `ridl_rt::task::noop_waker` that wake is discarded, so a frame loop that polls the future once per frame settles at most 32 claims per frame; a frame loop that polls with `ridl_rt::task::flag_waker` polls again while its flag was set, up to the loop's own limit of polls per frame. The future resolves only when the handler port fails, to `ProviderError::Claim`; every claim settled before the failure stays settled. `h` is held by value and `p` by `&mut` until the future is dropped.
    ///
    /// # Panics
    ///
    /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before `Handler::serve` is called. A program that must not panic makes the same comparison first, `h.catalog() == <Pump as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Pump` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
    ///
    /// # Parameter streams
    ///
    /// Commands and queries with one parameter stream return a Consumer for named elements or a ByteConsumer for bytes and text. Commands acknowledge delivery before driving the consumer. A plain query reply is computed after the upload ends; a duplex query drives the consumer and its named-element reply Source concurrently. Each member has one active slot, allocated when its upload starts and freed when the upload ends or its call stops; the slot of a duplex query, with its upload buffer, is freed when its reply stream ends or the call stops. Checked elements wait for readiness; a held element or byte suffix is offered before another pull. With nothing held, end and failure are delivered immediately, regardless of readiness. Terminal notifications occur once. Dropping serve interrupts unfinished uploads. Before driving an upload, serve queries the caller's forget. A query registers before querying; a command queries first, then registers and queries again only on NotForgotten. A forgotten query or abandoned command drops its consumer without polling it. A command forgotten after its parameter stream ended normally keeps consuming the queued chunks through End. ByteConsumer::poll_write must accept between one byte and the offered length for nonempty input; violating this contract panics.
    #[track_caller]
    pub fn serve<H, P>(mut h: H, p: &mut P) -> Serve<'_, H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
        super::Pump: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        check_catalog(::ridl_rt::port::Attached::catalog(&h));
        let state = match h
            .serve(
                <super::Pump as ::ridl_rt::contract::Interface>::NUMBER,
                &[::ridl_rt::contract::Ordinal(1u32), ::ridl_rt::contract::Ordinal(2u32)],
            )
        {
            Ok(()) => ServeState::Serving,
            Err(error) => ServeState::Refused(error),
        };
        Serve {
            handler: h,
            provider: p,
            buf: <super::Pump as ::ridl_rt::contract::Sizes<H::Encoding>>::CLAIM_BUFFER,
            state,
            streams: Streams::new(),
        }
    }
    ///The future `serve` returns over interface `Pump`. It holds the handler, the provider, and the claim buffer of `<Pump as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the encoding the handler port carries. It never resolves to `Ok`, and polling it again after it resolved panics.
    #[must_use = "claims are served only while the future is polled"]
    pub struct Serve<
        'a,
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    >
    where
        super::Pump: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        handler: H,
        provider: &'a mut P,
        buf: <super::Pump as ::ridl_rt::contract::Sizes<H::Encoding>>::ClaimBuffer,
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
        super::Pump: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {}
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > ::core::future::Future for Serve<'_, H, P>
    where
        super::Pump: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<H::Encoding>,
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
                                <super::Pump as ::ridl_rt::contract::Interface>::NUMBER,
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
        super::Pump: ::ridl_rt::contract::Sizes<H::Encoding>,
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
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Pump
    where
        super::Pump: ::ridl_rt::contract::Sizes<E>,
        super::PumpSumParams: ::ridl_rt::payload::Payload<E>,
        super::Level: ::ridl_rt::payload::Payload<E>,
        super::PumpPipeParams: ::ridl_rt::payload::Payload<E>,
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
    ///The traits a consumer of interface `Pump`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
    }
    ///The blocking provider face of interface `Pump`, under the crate's std feature. The serve function runs the async provider until its timeout or a port failure.
    #[cfg(feature = "std")]
    pub mod blocking {
        fn __deadline_after(
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::option::Option<::std::time::Instant> {
            timeout.and_then(|timeout| ::std::time::Instant::now().checked_add(timeout))
        }
        /// Serves interface `Pump`'s commands and queries with `p`, over the handler port `h`, on the calling thread, until the handler port fails or `timeout` passes: it is `block_on` over `serve`. A failure is returned as `serve`'s future resolves to it; the timeout is `Ok(())`, so a loop that also does other work can call this repeatedly. With `None` it returns only on a failure. `h` is dropped when this returns.
        ///
        /// # Panics
        ///
        /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::serve`. A program that must not panic makes the same comparison first, `h.catalog() == <Pump as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Pump` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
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
            super::super::Pump: ::ridl_rt::contract::Sizes<H::Encoding>,
            super::super::PumpSumParams: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::PumpPipeParams: ::ridl_rt::payload::Payload<H::Encoding>,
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
/// A hub with two pumps.
///
///The generated interaction face of interface `Hub`.
#[allow(clippy::module_inception)]
pub mod hub {
    #[track_caller]
    fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
        let expected = <super::Hub as ::ridl_rt::contract::Interface>::CATALOG;
        if *found != *expected {
            ::core::panic!(
                "the face of interface `Hub` was generated from catalog {:?}, but the port is attached to catalog {:?}",
                expected, found
            );
        }
    }
    ///The consumer face of interface `Hub`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, in scope through `prelude`.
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
        super::Hub: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Pump: super::pump::__ridl_face::__RidlFace<P::Encoding>,
    {
        ///The number of instances of nested member `pumps`.
        pub const PUMPS: ::core::primitive::usize = 2;
        /// The pumps.
        ///
        ///Returns a view of instance `index` of nested member `pumps`, or `None` when `index` is `Self::PUMPS` or more. The view is the nested interface's client over this client's port, which it borrows for the length of each port call, and it reads, subscribes and calls under the instance's interface number. Several views may be open at the same time.
        pub fn pumps(
            &self,
            index: ::core::primitive::usize,
        ) -> ::core::option::Option<
            super::pump::Client<::ridl_rt::port::Borrowed<'_, P>>,
        > {
            const ROWS: [::core::primitive::usize; 2] = [0, 1];
            if index >= Self::PUMPS {
                return ::core::option::Option::None;
            }
            let number = <super::Hub as ::ridl_rt::contract::Interface>::NESTED[ROWS[index]]
                .number;
            ::core::option::Option::Some(
                super::pump::Client::__ridl_view(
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
        super::Hub: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Pump: super::pump::__ridl_face::__RidlFace<P::Encoding>,
    {
        type Port = P;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Hub as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Hub` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: P) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            Client {
                port: ::core::cell::RefCell::new(port),
                iface: <super::Hub as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::Hub: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Pump: super::pump::__ridl_face::__RidlFace<P::Encoding>,
    {
        type Interface = super::Hub;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::Hub: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Pump: super::pump::__ridl_face::__RidlFace<P::Encoding>,
    {}
    /// What an application implements to serve interface `Hub`'s calls.
    ///
    /// The calls of an instance of a nested member are served by the provider the member's accessor returns, which implements the nested interface's own `Provider`.
    pub trait Provider {
        ///The provider of the instances of nested member `pumps`.
        type Pumps: super::pump::Provider;
        /// The pumps.
        ///
        ///Returns the provider of instance `index` of nested member `pumps`, which serves the commands and queries of that instance. `serve` calls it only with an `index` below 2, the member's count.
        fn pumps(&mut self, index: ::core::primitive::usize) -> &mut Self::Pumps;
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
        super::Hub: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Pump: super::pump::__ridl_face::__RidlFace<H::Encoding>,
    {
        if buf.len()
            < <super::Hub as ::ridl_rt::contract::Sizes<H::Encoding>>::MAX_BUFFER_SIZE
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
                    if let ::core::option::Option::Some(index) = [0, 1]
                        .iter()
                        .position(|&row| {
                            <super::Hub as ::ridl_rt::contract::Interface>::NESTED[row]
                                .number == claim.iface
                        })
                    {
                        <super::Pump as super::pump::__ridl_face::__RidlFace<
                            H::Encoding,
                        >>::streams_claim::<
                            H,
                            P::Pumps,
                        >(
                            &mut streams.pumps[index],
                            h,
                            <P as Provider>::pumps(p, index),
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
            super::super::Pump: super::super::pump::__ridl_face::__RidlFace<H::Encoding>,
        {
            pub(super) __started: bool,
            pub(super) __port: ::core::marker::PhantomData<H>,
            pub(super) pumps: [<super::super::Pump as super::super::pump::__ridl_face::__RidlFace<
                H::Encoding,
            >>::Streams<H, P::Pumps>; 2],
        }
    }
    use __ridl_streams::Streams;
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > Streams<H, P>
    where
        super::Hub: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Pump: super::pump::__ridl_face::__RidlFace<H::Encoding>,
    {
        pub(crate) fn new() -> Self {
            Streams {
                __started: false,
                __port: ::core::marker::PhantomData,
                pumps: ::core::array::from_fn(|_| <super::Pump as super::pump::__ridl_face::__RidlFace<
                    H::Encoding,
                >>::streams_new::<H, P::Pumps>()),
            }
        }
        pub(crate) fn take_started(&mut self) -> bool {
            let mut started = ::core::mem::take(&mut self.__started);
            for streams in &mut self.pumps {
                started
                    |= <super::Pump as super::pump::__ridl_face::__RidlFace<
                        H::Encoding,
                    >>::streams_take_started::<H, P::Pumps>(streams);
            }
            started
        }
        pub(crate) fn stop(&mut self, h: &mut H) {
            for streams in &mut self.pumps {
                <super::Pump as super::pump::__ridl_face::__RidlFace<
                    H::Encoding,
                >>::streams_stop::<H, P::Pumps>(streams, h);
            }
        }
    }
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > Streams<H, P>
    where
        super::Hub: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Pump: super::pump::__ridl_face::__RidlFace<H::Encoding>,
    {
        pub(crate) fn drive(
            &mut self,
            h: &mut H,
            p: &mut P,
            cx: &mut ::core::task::Context<'_>,
            _budget: &mut usize,
        ) -> bool {
            let mut again = false;
            for (index, streams) in self.pumps.iter_mut().enumerate() {
                let mut instance_budget = SERVE_BUDGET;
                again
                    |= <super::Pump as super::pump::__ridl_face::__RidlFace<
                        H::Encoding,
                    >>::streams_drive::<
                        H,
                        P::Pumps,
                    >(
                        streams,
                        h,
                        <P as Provider>::pumps(&mut *p, index),
                        cx,
                        &mut instance_budget,
                    );
            }
            again
        }
    }
    /// Serves interface `Hub`'s commands and queries with `p`, over the handler port `h`, and returns the future that does the serving. `Handler::serve` is called with the interface's command and query ordinals when this function runs; a refusal is a future that is ready with `ProviderError::Serve`. Each poll of the future registers its interest in the interface's claims, then takes and settles the claims the handler has, at most 32 in one poll, so that one poll does not hold a single-threaded executor while callers keep sending. A poll that took 32 claims wakes the future's waker and is `Pending`, so the executor polls it again after other tasks have run; a poll that found no claim left before 32 is `Pending`, and wakes the future only when a stream it drives may have more to send or was started by that poll. Under `ridl_rt::task::noop_waker` that wake is discarded, so a frame loop that polls the future once per frame settles at most 32 claims per frame; a frame loop that polls with `ridl_rt::task::flag_waker` polls again while its flag was set, up to the loop's own limit of polls per frame. The future resolves only when the handler port fails, to `ProviderError::Claim`; every claim settled before the failure stays settled. `h` is held by value and `p` by `&mut` until the future is dropped.
    ///
    /// # Panics
    ///
    /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before `Handler::serve` is called. A program that must not panic makes the same comparison first, `h.catalog() == <Hub as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Hub` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
    ///
    /// # Nested members
    ///
    /// `Handler::serve` is also called under the number of each instance of nested member `pumps`, with the nested interface's command and query ordinals, and each poll registers its interest in the claims of each of those numbers. A claim under an instance's number is served by the provider that the member's accessor on `Provider` returns for that instance, as the nested interface's own `serve` would serve it. A refusal of any of those calls is a future that is ready with `ProviderError::Serve`: the calls stop at the first refusal, and the numbers served before it stay registered with the handler, because `Handler` has no call that withdraws a number. The interface has no call of its own, so its own number is not served. Each instance of a nested member whose interface has a stream member or an upload runs its own streams: the same member of two instances runs at the same time, and a second call of a member of one instance that still runs is settled `Transport::Busy`. Each poll first drives the streams of the interface's own members, then those of each instance in the member's order, then takes claims. The own streams and the claims share the budget of the poll; each instance is driven under a budget of 32 of its own, so the streams of the instances before it cannot starve it or the claims. Dropping the future interrupts the streams of every instance.
    #[track_caller]
    pub fn serve<H, P>(mut h: H, p: &mut P) -> Serve<'_, H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
        super::Hub: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Pump: super::pump::__ridl_face::__RidlFace<H::Encoding>,
    {
        check_catalog(::ridl_rt::port::Attached::catalog(&h));
        let state = match h
            .serve(
                <super::Hub as ::ridl_rt::contract::Interface>::NESTED[0].number,
                &[::ridl_rt::contract::Ordinal(1u32), ::ridl_rt::contract::Ordinal(2u32)],
            )
            .and_then(|()| {
                h
                    .serve(
                        <super::Hub as ::ridl_rt::contract::Interface>::NESTED[1].number,
                        &[
                            ::ridl_rt::contract::Ordinal(1u32),
                            ::ridl_rt::contract::Ordinal(2u32),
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
            buf: <super::Hub as ::ridl_rt::contract::Sizes<H::Encoding>>::CLAIM_BUFFER,
            state,
            streams: Streams::new(),
        }
    }
    ///The future `serve` returns over interface `Hub`. It holds the handler, the provider, and the claim buffer of `<Hub as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the encoding the handler port carries. It never resolves to `Ok`, and polling it again after it resolved panics.
    #[must_use = "claims are served only while the future is polled"]
    pub struct Serve<
        'a,
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    >
    where
        super::Hub: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Pump: super::pump::__ridl_face::__RidlFace<H::Encoding>,
    {
        handler: H,
        provider: &'a mut P,
        buf: <super::Hub as ::ridl_rt::contract::Sizes<H::Encoding>>::ClaimBuffer,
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
        super::Hub: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Pump: super::pump::__ridl_face::__RidlFace<H::Encoding>,
    {}
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > ::core::future::Future for Serve<'_, H, P>
    where
        super::Hub: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Pump: super::pump::__ridl_face::__RidlFace<H::Encoding>,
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
                                <super::Hub as ::ridl_rt::contract::Interface>::NESTED[0]
                                    .number,
                            ),
                            cx.waker(),
                        );
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Hub as ::ridl_rt::contract::Interface>::NESTED[1]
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
        super::Hub: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Pump: super::pump::__ridl_face::__RidlFace<H::Encoding>,
    {
        fn drop(&mut self) {
            self.streams.stop(&mut self.handler);
        }
    }
    pub(crate) mod __ridl_face {
        pub trait __RidlFace<E: ::ridl_rt::encoding::Encoding> {}
    }
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Hub
    where
        super::Hub: ::ridl_rt::contract::Sizes<E>,
    {}
    ///The traits a consumer of interface `Hub`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `with_timeout`, `set_timeout` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
        #[cfg(feature = "std")]
        pub use ::ridl_rt::face::Timeout;
    }
    ///The blocking face of interface `Hub`, under the crate's `std` feature: `Client`, and `serve` when the interface declares a command or a query, as `ridl_rt::task::block_on` over the async face's futures, each bounded by a timeout. What a call does is the future's; this module adds the thread's wait and the timeout.
    #[cfg(feature = "std")]
    pub mod blocking {
        fn __deadline_after(
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::option::Option<::std::time::Instant> {
            timeout.and_then(|timeout| ::std::time::Instant::now().checked_add(timeout))
        }
        ///The blocking consumer face of interface `Hub`: the async `Client` with a timeout, over the same ports. Every call is `ridl_rt::task::block_on` over the async call's future, so a call parks the calling thread until its outcome or this client's timeout. The port measures the bound of a sent call and ends the call with the expired outcome when it decides that the call is lost; a runtime that also wakes the waiter then ends a blocking call with no client timeout. `ridl-loopback` expires a call only when it is read and wakes nobody when its clock is advanced, so over it a call that no provider serves returns only at this client's timeout. The timeout is `None` until `with_timeout` or `set_timeout` sets it, and with none a call returns only with its outcome, or with the expired outcome of a port that decides the call is lost and wakes the waiter. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `with_timeout` and `set_timeout` are `ridl_rt::face::Timeout`'s, all in scope through the parent module's `prelude`.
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
            super::super::Hub: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Pump: super::super::pump::__ridl_face::__RidlFace<P::Encoding>,
        {
            /// The pumps.
            ///
            ///Returns a view of instance `index` of nested member `pumps`, as `super::Client::pumps` does, or `None` when `index` is `super::Client::PUMPS` or more. The view is the nested interface's client.
            pub fn pumps(
                &self,
                index: ::core::primitive::usize,
            ) -> ::core::option::Option<
                super::super::pump::Client<::ridl_rt::port::Borrowed<'_, P>>,
            > {
                super::Client::pumps(&self.inner, index)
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
            super::super::Hub: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Pump: super::super::pump::__ridl_face::__RidlFace<P::Encoding>,
        {
            type Port = P;
            /// Binds the face to a port, with no timeout. The port is held by value: pass a handle, or a `&mut` borrow of one.
            ///
            /// # Panics
            ///
            /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::Client`'s `new`. A program that must not panic makes the same comparison first, `port.catalog() == <Hub as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Hub` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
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
            super::super::Hub: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Pump: super::super::pump::__ridl_face::__RidlFace<P::Encoding>,
        {
            type Interface = super::super::Hub;
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::ConsumerFace for Client<P>
        where
            super::super::Hub: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Pump: super::super::pump::__ridl_face::__RidlFace<P::Encoding>,
        {}
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Timeout for Client<P>
        where
            super::super::Hub: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Pump: super::super::pump::__ridl_face::__RidlFace<P::Encoding>,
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
        /// Serves interface `Hub`'s commands and queries with `p`, over the handler port `h`, on the calling thread, until the handler port fails or `timeout` passes: it is `block_on` over `serve`. A failure is returned as `serve`'s future resolves to it; the timeout is `Ok(())`, so a loop that also does other work can call this repeatedly. With `None` it returns only on a failure. `h` is dropped when this returns.
        ///
        /// # Panics
        ///
        /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::serve`. A program that must not panic makes the same comparison first, `h.catalog() == <Hub as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Hub` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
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
            super::super::Hub: ::ridl_rt::contract::Sizes<H::Encoding>,
            super::super::Pump: super::super::pump::__ridl_face::__RidlFace<H::Encoding>,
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
/// A tap with a stream query and nothing else.
///
///The generated interaction face of interface `Tap`.
#[allow(clippy::module_inception)]
pub mod tap {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct TailCorrelation(pub ::ridl_rt::port::Correlation);
    #[track_caller]
    fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
        let expected = <super::Tap as ::ridl_rt::contract::Interface>::CATALOG;
        if *found != *expected {
            ::core::panic!(
                "the face of interface `Tap` was generated from catalog {:?}, but the port is attached to catalog {:?}",
                expected, found
            );
        }
    }
    ///The consumer face of interface `Tap`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, in scope through `prelude`.
    pub struct Client<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: P,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > Client<P>
    where
        super::Tap: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        /// Reads the last `count` levels.
        ///
        /// Sends query `tail` and returns its future, which resolves to the reply stream, `TailStream`, once the first element or the end of the stream arrived. The call is sent when this method runs, not when the future is first polled. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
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
        pub fn tail(&mut self, count: super::Level) -> TailCall<'_, P> {
            let __arg = count;
            let deadline = <super::TapTail as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.now().0.saturating_add(max.0),
                ));
            let phase = match send_tail(&mut self.port, self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            &mut self.port,
                            correlation.0,
                            deadline,
                        );
                    }
                    TailPhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => TailPhase::Unsent(__arg),
                Err(error) => TailPhase::Failed(error),
            };
            TailCall {
                port: Some(&mut self.port),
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
            Client { port, iface }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Bind for Client<P>
    where
        super::Tap: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Port = P;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Tap as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Tap` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: P) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            Client {
                port,
                iface: <super::Tap as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::Tap: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Interface = super::Tap;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::Tap: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {}
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum StreamState {
        First(usize),
        Open,
        Refused(::ridl_rt::error::CallError),
        Stopped,
        Done,
    }
    ///The future of query `tail`, returned by `Client::tail`. It resolves to `TailStream`, the reply stream, once its first element or its end arrived; to `ClientError::Send` when the call was not sent, including `SendError::Busy` when no slot was free within the call's bound; and to the outcome the provider settled when it failed the call before any element. Once the call was sent, the future resolves only to what the port returns: it hands the call's deadline to the port with `Caller::expire_at` when it sends, and the port decides when the call is lost and which expired outcome it then returns. A first chunk that is no legal element resolves it to the stream, which yields the refusal, `Transport::Corrupt`, as its one error. Each poll registers its interest, reads the port once, and returns. Dropping the future while it waits calls `Caller::forget` on the call, which interrupts the stream; a future that resolved to an error has already done so, and one that resolved to the stream handed the call to it. Polling it again after it resolved panics.
    #[must_use = "the query was sent, or waits for a slot; its stream is taken only when the future is polled"]
    pub struct TailCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: ::core::option::Option<&'a mut P>,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: TailPhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum TailPhase {
        Unsent(super::Level),
        Waiting(TailCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > TailCall<'_, P>
    where
        super::Tap: ::ridl_rt::contract::Sizes<P::Encoding>,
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
                None => panic!("`TailCall` polled after completion"),
            }
        }
    }
    impl<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for TailCall<'a, P>
    where
        super::Tap: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<
            TailStream<'a, P>,
            ::ridl_rt::error::ClientError,
        >;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, TailPhase::Done) {
                    TailPhase::Done => panic!("`TailCall` polled after completion"),
                    TailPhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    TailPhase::Unsent(__arg) => {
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
                        match send_tail(port, iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = deadline {
                                    port.expire_at(correlation.0, deadline);
                                }
                                this.phase = TailPhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = TailPhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    TailPhase::Waiting(correlation) => {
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
                                this.phase = TailPhase::Waiting(correlation);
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
                            None => panic!("`TailCall` polled after completion"),
                        };
                        return ::core::task::Poll::Ready(
                            Ok(TailStream {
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
    > ::core::ops::Drop for TailCall<'_, P> {
        fn drop(&mut self) {
            if let (Some(port), TailPhase::Waiting(correlation)) = (
                &mut self.port,
                &self.phase,
            ) {
                port.forget(correlation.0);
            }
        }
    }
    ///The reply stream of query `tail`, which `TailCall` resolves to. `poll_next` is the pull API, the whole face on a target without `std`: it registers the stream's interest, pulls one chunk, and verifies and decodes it as one element; `next` awaits it. An element that fails its check refuses the stream with `Contract::InvalidValue`, and a chunk that is no well-formed element, or longer than any legal one, refuses it with `Transport::Corrupt`: the stream is aborted with that outcome, which the provider reads from its next push, and the refusal is the one error the stream yields; the call is kept until the stream is dropped. A stream the provider stopped yields its outcome, `Transport::Interrupted` for a stop on purpose, as its one error, and the call is forgotten at once, as it is after the end. After the end or an error every later `poll_next` is `Ready(None)`. Dropping the stream forgets the call, once, unless the end or the provider's failure already did; before the end that interrupts the stream (ridl §12).
    #[must_use = "dropping the stream before its end interrupts it"]
    pub struct TailStream<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    >
    where
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        port: &'a mut P,
        correlation: TailCorrelation,
        buffer: <super::Reading as ::ridl_rt::payload::Payload<P::Encoding>>::Buffer,
        state: StreamState,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > TailStream<'_, P>
    where
        super::Tap: ::ridl_rt::contract::Sizes<P::Encoding>,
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
    > ::core::ops::Drop for TailStream<'_, P>
    where
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn drop(&mut self) {
            if self.state != StreamState::Done {
                self.port.forget(self.correlation.0);
            }
        }
    }
    pub(crate) fn send_tail<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        count: &super::Level,
    ) -> ::core::result::Result<TailCorrelation, ::ridl_rt::port::SendError>
    where
        super::Tap: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = count;
        <super::TapTail as ::ridl_rt::contract::Query>::require(__arg)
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
            .map(TailCorrelation)
    }
    /// What an application implements to serve interface `Tap`'s calls.
    ///
    /// An argument is taken by reference because `serve` reads it again when it evaluates a query's `ensure` clauses.
    pub trait Provider {
        ///The source of query `tail`'s reply stream, which `serve` polls for each `Reading` it sends.
        type Tail: ::ridl_rt::face::Source<Item = super::Reading>;
        /// Reads the last `count` levels.
        ///
        ///Serves query `tail`, whose reply is a stream of `Reading`: it returns the source `serve` drives. `serve` polls the source at most once per poll of its own, and only while the stream's window has room; it checks each element against its type before it is sent and ends the stream with `Contract::InvalidValue` on the first one that fails, sends `Ready(None)` as the end of the stream, and an `Interrupted` as `Transport::Interrupted`. The source is dropped once the stream ended, failed, or the caller stopped reading it. `ensure` clauses are not evaluated on a streamed reply.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `count`
        ///   - range 0 ..= 100
        fn tail(&mut self, count: &super::Level) -> Self::Tail;
    }
    impl<H, P> Streams<H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler,
        P: Provider,
        super::Tap: ::ridl_rt::contract::Sizes<H::Encoding>,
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
                            match <super::TapTail as ::ridl_rt::contract::Query>::require(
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
                                    if streams.tail.is_some() {
                                        h.settle(
                                            claim.id,
                                            Err(
                                                ::ridl_rt::error::CallError::Transport(
                                                    ::ridl_rt::error::Transport::Busy,
                                                ),
                                            ),
                                        )
                                    } else {
                                        streams.tail = Some(
                                            __ridl_boxed(|| StreamSlot {
                                                claim: claim.id,
                                                source: Provider::tail(&mut *p, &__arg),
                                                buffer: <super::Reading as ::ridl_rt::payload::Payload<
                                                    H::Encoding,
                                                >>::BUFFER,
                                                held: None,
                                            }),
                                        );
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
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler,
        P: Provider,
        super::Tap: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        if buf.len()
            < <super::Tap as ::ridl_rt::contract::Sizes<H::Encoding>>::MAX_BUFFER_SIZE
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
                        != <super::Tap as ::ridl_rt::contract::Interface>::NUMBER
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
    type __RidlSlot<S> = ::core::option::Option<::std::boxed::Box<S>>;
    #[inline(never)]
    fn __ridl_boxed<S>(make: impl ::core::ops::FnOnce() -> S) -> ::std::boxed::Box<S> {
        ::std::boxed::Box::new(make())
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
            pub(super) tail: __RidlSlot<
                StreamSlot<P::Tail, ElementBuffer<H, super::super::Reading>>,
            >,
        }
    }
    use __ridl_streams::Streams;
    fn drive_stream<H, T, S>(
        h: &mut H,
        slot: &mut __RidlSlot<StreamSlot<S, ElementBuffer<H, T>>>,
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
        super::Tap: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        pub(crate) fn new() -> Self {
            Streams {
                __started: false,
                __port: ::core::marker::PhantomData,
                tail: None,
            }
        }
        pub(crate) fn take_started(&mut self) -> bool {
            ::core::mem::take(&mut self.__started)
        }
        pub(crate) fn stop(&mut self, h: &mut H) {
            if let Some(stream) = self.tail.take() {
                let _ = h
                    .abort_claim(
                        stream.claim,
                        ::ridl_rt::port::REPLY_STREAM,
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
        super::Tap: ::ridl_rt::contract::Sizes<H::Encoding>,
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
            if let Some(stream) = self.tail.as_ref() {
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
                    self.tail = None;
                }
            }
            again
                |= drive_stream::<
                    H,
                    super::Reading,
                    P::Tail,
                >(h, &mut self.tail, cx, budget);
            again
        }
    }
    /// Serves interface `Tap`'s commands and queries with `p`, over the handler port `h`, and returns the future that does the serving. `Handler::serve` is called with the interface's command and query ordinals when this function runs; a refusal is a future that is ready with `ProviderError::Serve`. Each poll of the future registers its interest in the interface's claims, then takes and settles the claims the handler has, at most 32 in one poll, so that one poll does not hold a single-threaded executor while callers keep sending. A poll that took 32 claims wakes the future's waker and is `Pending`, so the executor polls it again after other tasks have run; a poll that found no claim left before 32 is `Pending` without waking it. Under `ridl_rt::task::noop_waker` that wake is discarded, so a frame loop that polls the future once per frame settles at most 32 claims per frame; a frame loop that polls with `ridl_rt::task::flag_waker` polls again while its flag was set, up to the loop's own limit of polls per frame. The future resolves only when the handler port fails, to `ProviderError::Claim`; every claim settled before the failure stays settled. `h` is held by value and `p` by `&mut` until the future is dropped.
    ///
    /// # Panics
    ///
    /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before `Handler::serve` is called. A program that must not panic makes the same comparison first, `h.catalog() == <Tap as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Tap` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
    ///
    /// # Streamed replies
    ///
    /// A query whose reply is a stream is served from the source its `Provider` method returns, once the arguments and the `require` clauses pass. Each poll of the future first drives every stream it holds, then takes claims: a stream whose last element found the window full pushes that element again, after it registered its interest in the stream, and polls its source only once the element was taken; otherwise the source is polled once, which counts as one of the 32 claims of the poll. An element is encoded into the buffer of its running stream and checked against its type before it is pushed; one that fails stops the stream with `Contract::InvalidValue` and is not sent. `Ready(None)` ends the stream, and the claim is settled `Ok`; `Ready(Some(Err(Interrupted)))` stops it with `Transport::Interrupted`; a push above the member's limit (`PushError::TooLarge`) stops it with `Transport::Interrupted`; a push the caller refused or stopped reading (`PushError::Failed`) ends the claim. The source is dropped once its stream ended or stopped. The buffer of a stream is allocated when the stream starts and freed when the source is dropped. The future drives one stream per member at a time: a call of a member whose stream is still running is settled `Transport::Busy`. Before driving a source, the future registers with `wake_on_claim_forget` and queries `claim_forget`. A reported forget drops the source without polling it and frees the member. A runtime using the provided defaults reports no forget; there a pending source keeps the member busy until its next push fails. Dropping the future stops every stream it still drives with `Transport::Interrupted` and drops its source.
    #[track_caller]
    pub fn serve<H, P>(mut h: H, p: &mut P) -> Serve<'_, H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
        super::Tap: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        check_catalog(::ridl_rt::port::Attached::catalog(&h));
        let state = match h
            .serve(
                <super::Tap as ::ridl_rt::contract::Interface>::NUMBER,
                &[::ridl_rt::contract::Ordinal(1u32)],
            )
        {
            Ok(()) => ServeState::Serving,
            Err(error) => ServeState::Refused(error),
        };
        Serve {
            handler: h,
            provider: p,
            buf: <super::Tap as ::ridl_rt::contract::Sizes<H::Encoding>>::CLAIM_BUFFER,
            state,
            streams: Streams::new(),
        }
    }
    ///The future `serve` returns over interface `Tap`. It holds the handler, the provider, and the claim buffer of `<Tap as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the encoding the handler port carries. It never resolves to `Ok`, and polling it again after it resolved panics.
    #[must_use = "claims are served only while the future is polled"]
    pub struct Serve<
        'a,
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    >
    where
        super::Tap: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        handler: H,
        provider: &'a mut P,
        buf: <super::Tap as ::ridl_rt::contract::Sizes<H::Encoding>>::ClaimBuffer,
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
        super::Tap: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
    {}
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > ::core::future::Future for Serve<'_, H, P>
    where
        super::Tap: ::ridl_rt::contract::Sizes<H::Encoding>,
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
                                <super::Tap as ::ridl_rt::contract::Interface>::NUMBER,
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
        super::Tap: ::ridl_rt::contract::Sizes<H::Encoding>,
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
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Tap
    where
        super::Tap: ::ridl_rt::contract::Sizes<E>,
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
    ///The traits a consumer of interface `Tap`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
    }
}
/// A spout that nests a tap and has no call of its own.
///
///The generated interaction face of interface `Spout`.
#[allow(clippy::module_inception)]
pub mod spout {
    #[track_caller]
    fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
        let expected = <super::Spout as ::ridl_rt::contract::Interface>::CATALOG;
        if *found != *expected {
            ::core::panic!(
                "the face of interface `Spout` was generated from catalog {:?}, but the port is attached to catalog {:?}",
                expected, found
            );
        }
    }
    ///The consumer face of interface `Spout`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, in scope through `prelude`.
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
        super::Spout: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Tap: super::tap::__ridl_face::__RidlFace<P::Encoding>,
    {
        /// The tap.
        ///
        ///Returns a view of nested member `tap`. The view is the nested interface's client over this client's port, which it borrows for the length of each port call, and it reads, subscribes and calls under the instance's interface number. Several views may be open at the same time.
        pub fn tap(&self) -> super::tap::Client<::ridl_rt::port::Borrowed<'_, P>> {
            let number = <super::Spout as ::ridl_rt::contract::Interface>::NESTED[0]
                .number;
            super::tap::Client::__ridl_view(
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
        super::Spout: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Tap: super::tap::__ridl_face::__RidlFace<P::Encoding>,
    {
        type Port = P;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Spout as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Spout` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: P) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            Client {
                port: ::core::cell::RefCell::new(port),
                iface: <super::Spout as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::Spout: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Tap: super::tap::__ridl_face::__RidlFace<P::Encoding>,
    {
        type Interface = super::Spout;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::Spout: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Tap: super::tap::__ridl_face::__RidlFace<P::Encoding>,
    {}
    /// What an application implements to serve interface `Spout`'s calls.
    ///
    /// The calls of an instance of a nested member are served by the provider the member's accessor returns, which implements the nested interface's own `Provider`.
    pub trait Provider {
        ///The provider of the instances of nested member `tap`.
        type Tap: super::tap::Provider;
        /// The tap.
        ///
        ///Returns the provider of nested member `tap`, which serves the commands and queries of that instance.
        fn tap(&mut self) -> &mut Self::Tap;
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
        super::Spout: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Tap: super::tap::__ridl_face::__RidlFace<H::Encoding>,
    {
        if buf.len()
            < <super::Spout as ::ridl_rt::contract::Sizes<H::Encoding>>::MAX_BUFFER_SIZE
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
                        == <super::Spout as ::ridl_rt::contract::Interface>::NESTED[0]
                            .number
                    {
                        <super::Tap as super::tap::__ridl_face::__RidlFace<
                            H::Encoding,
                        >>::streams_claim::<
                            H,
                            P::Tap,
                        >(&mut streams.tap, h, <P as Provider>::tap(p), &claim, buf)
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
            super::super::Tap: super::super::tap::__ridl_face::__RidlFace<H::Encoding>,
        {
            pub(super) __started: bool,
            pub(super) __port: ::core::marker::PhantomData<H>,
            pub(super) tap: <super::super::Tap as super::super::tap::__ridl_face::__RidlFace<
                H::Encoding,
            >>::Streams<H, P::Tap>,
        }
    }
    use __ridl_streams::Streams;
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > Streams<H, P>
    where
        super::Spout: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Tap: super::tap::__ridl_face::__RidlFace<H::Encoding>,
    {
        pub(crate) fn new() -> Self {
            Streams {
                __started: false,
                __port: ::core::marker::PhantomData,
                tap: <super::Tap as super::tap::__ridl_face::__RidlFace<
                    H::Encoding,
                >>::streams_new::<H, P::Tap>(),
            }
        }
        pub(crate) fn take_started(&mut self) -> bool {
            let mut started = ::core::mem::take(&mut self.__started);
            started
                |= <super::Tap as super::tap::__ridl_face::__RidlFace<
                    H::Encoding,
                >>::streams_take_started::<H, P::Tap>(&mut self.tap);
            started
        }
        pub(crate) fn stop(&mut self, h: &mut H) {
            <super::Tap as super::tap::__ridl_face::__RidlFace<
                H::Encoding,
            >>::streams_stop::<H, P::Tap>(&mut self.tap, h);
        }
    }
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > Streams<H, P>
    where
        super::Spout: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Tap: super::tap::__ridl_face::__RidlFace<H::Encoding>,
    {
        pub(crate) fn drive(
            &mut self,
            h: &mut H,
            p: &mut P,
            cx: &mut ::core::task::Context<'_>,
            _budget: &mut usize,
        ) -> bool {
            let mut again = false;
            let mut instance_budget = SERVE_BUDGET;
            again
                |= <super::Tap as super::tap::__ridl_face::__RidlFace<
                    H::Encoding,
                >>::streams_drive::<
                    H,
                    P::Tap,
                >(
                    &mut self.tap,
                    h,
                    <P as Provider>::tap(&mut *p),
                    cx,
                    &mut instance_budget,
                );
            again
        }
    }
    /// Serves interface `Spout`'s commands and queries with `p`, over the handler port `h`, and returns the future that does the serving. `Handler::serve` is called with the interface's command and query ordinals when this function runs; a refusal is a future that is ready with `ProviderError::Serve`. Each poll of the future registers its interest in the interface's claims, then takes and settles the claims the handler has, at most 32 in one poll, so that one poll does not hold a single-threaded executor while callers keep sending. A poll that took 32 claims wakes the future's waker and is `Pending`, so the executor polls it again after other tasks have run; a poll that found no claim left before 32 is `Pending`, and wakes the future only when a stream it drives may have more to send or was started by that poll. Under `ridl_rt::task::noop_waker` that wake is discarded, so a frame loop that polls the future once per frame settles at most 32 claims per frame; a frame loop that polls with `ridl_rt::task::flag_waker` polls again while its flag was set, up to the loop's own limit of polls per frame. The future resolves only when the handler port fails, to `ProviderError::Claim`; every claim settled before the failure stays settled. `h` is held by value and `p` by `&mut` until the future is dropped.
    ///
    /// # Panics
    ///
    /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before `Handler::serve` is called. A program that must not panic makes the same comparison first, `h.catalog() == <Spout as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Spout` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
    ///
    /// # Nested members
    ///
    /// `Handler::serve` is also called under the number of each instance of nested member `tap`, with the nested interface's command and query ordinals, and each poll registers its interest in the claims of each of those numbers. A claim under an instance's number is served by the provider that the member's accessor on `Provider` returns for that instance, as the nested interface's own `serve` would serve it. A refusal of any of those calls is a future that is ready with `ProviderError::Serve`: the calls stop at the first refusal, and the numbers served before it stay registered with the handler, because `Handler` has no call that withdraws a number. The interface has no call of its own, so its own number is not served. Each instance of a nested member whose interface has a stream member or an upload runs its own streams: the same member of two instances runs at the same time, and a second call of a member of one instance that still runs is settled `Transport::Busy`. Each poll first drives the streams of the interface's own members, then those of each instance in the member's order, then takes claims. The own streams and the claims share the budget of the poll; each instance is driven under a budget of 32 of its own, so the streams of the instances before it cannot starve it or the claims. Dropping the future interrupts the streams of every instance.
    #[track_caller]
    pub fn serve<H, P>(mut h: H, p: &mut P) -> Serve<'_, H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
        super::Spout: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Tap: super::tap::__ridl_face::__RidlFace<H::Encoding>,
    {
        check_catalog(::ridl_rt::port::Attached::catalog(&h));
        let state = match h
            .serve(
                <super::Spout as ::ridl_rt::contract::Interface>::NESTED[0].number,
                &[::ridl_rt::contract::Ordinal(1u32)],
            )
        {
            Ok(()) => ServeState::Serving,
            Err(error) => ServeState::Refused(error),
        };
        Serve {
            handler: h,
            provider: p,
            buf: <super::Spout as ::ridl_rt::contract::Sizes<H::Encoding>>::CLAIM_BUFFER,
            state,
            streams: Streams::new(),
        }
    }
    ///The future `serve` returns over interface `Spout`. It holds the handler, the provider, and the claim buffer of `<Spout as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the encoding the handler port carries. It never resolves to `Ok`, and polling it again after it resolved panics.
    #[must_use = "claims are served only while the future is polled"]
    pub struct Serve<
        'a,
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    >
    where
        super::Spout: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Tap: super::tap::__ridl_face::__RidlFace<H::Encoding>,
    {
        handler: H,
        provider: &'a mut P,
        buf: <super::Spout as ::ridl_rt::contract::Sizes<H::Encoding>>::ClaimBuffer,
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
        super::Spout: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Tap: super::tap::__ridl_face::__RidlFace<H::Encoding>,
    {}
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > ::core::future::Future for Serve<'_, H, P>
    where
        super::Spout: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Tap: super::tap::__ridl_face::__RidlFace<H::Encoding>,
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
                                <super::Spout as ::ridl_rt::contract::Interface>::NESTED[0]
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
        super::Spout: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Tap: super::tap::__ridl_face::__RidlFace<H::Encoding>,
    {
        fn drop(&mut self) {
            self.streams.stop(&mut self.handler);
        }
    }
    pub(crate) mod __ridl_face {
        pub trait __RidlFace<E: ::ridl_rt::encoding::Encoding> {}
    }
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Spout
    where
        super::Spout: ::ridl_rt::contract::Sizes<E>,
    {}
    ///The traits a consumer of interface `Spout`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `with_timeout`, `set_timeout` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
        #[cfg(feature = "std")]
        pub use ::ridl_rt::face::Timeout;
    }
    ///The blocking face of interface `Spout`, under the crate's `std` feature: `Client`, and `serve` when the interface declares a command or a query, as `ridl_rt::task::block_on` over the async face's futures, each bounded by a timeout. What a call does is the future's; this module adds the thread's wait and the timeout.
    #[cfg(feature = "std")]
    pub mod blocking {
        fn __deadline_after(
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::option::Option<::std::time::Instant> {
            timeout.and_then(|timeout| ::std::time::Instant::now().checked_add(timeout))
        }
        ///The blocking consumer face of interface `Spout`: the async `Client` with a timeout, over the same ports. Every call is `ridl_rt::task::block_on` over the async call's future, so a call parks the calling thread until its outcome or this client's timeout. The port measures the bound of a sent call and ends the call with the expired outcome when it decides that the call is lost; a runtime that also wakes the waiter then ends a blocking call with no client timeout. `ridl-loopback` expires a call only when it is read and wakes nobody when its clock is advanced, so over it a call that no provider serves returns only at this client's timeout. The timeout is `None` until `with_timeout` or `set_timeout` sets it, and with none a call returns only with its outcome, or with the expired outcome of a port that decides the call is lost and wakes the waiter. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `with_timeout` and `set_timeout` are `ridl_rt::face::Timeout`'s, all in scope through the parent module's `prelude`.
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
            super::super::Spout: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Tap: super::super::tap::__ridl_face::__RidlFace<P::Encoding>,
        {
            /// The tap.
            ///
            ///Returns a view of nested member `tap`, as `super::Client::tap` does. The view is the nested interface's client.
            pub fn tap(
                &self,
            ) -> super::super::tap::Client<::ridl_rt::port::Borrowed<'_, P>> {
                super::Client::tap(&self.inner)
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
            super::super::Spout: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Tap: super::super::tap::__ridl_face::__RidlFace<P::Encoding>,
        {
            type Port = P;
            /// Binds the face to a port, with no timeout. The port is held by value: pass a handle, or a `&mut` borrow of one.
            ///
            /// # Panics
            ///
            /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::Client`'s `new`. A program that must not panic makes the same comparison first, `port.catalog() == <Spout as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Spout` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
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
            super::super::Spout: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Tap: super::super::tap::__ridl_face::__RidlFace<P::Encoding>,
        {
            type Interface = super::super::Spout;
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::ConsumerFace for Client<P>
        where
            super::super::Spout: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Tap: super::super::tap::__ridl_face::__RidlFace<P::Encoding>,
        {}
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Timeout for Client<P>
        where
            super::super::Spout: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Tap: super::super::tap::__ridl_face::__RidlFace<P::Encoding>,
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
        /// Serves interface `Spout`'s commands and queries with `p`, over the handler port `h`, on the calling thread, until the handler port fails or `timeout` passes: it is `block_on` over `serve`. A failure is returned as `serve`'s future resolves to it; the timeout is `Ok(())`, so a loop that also does other work can call this repeatedly. With `None` it returns only on a failure. `h` is dropped when this returns.
        ///
        /// # Panics
        ///
        /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::serve`. A program that must not panic makes the same comparison first, `h.catalog() == <Spout as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Spout` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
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
            super::super::Spout: ::ridl_rt::contract::Sizes<H::Encoding>,
            super::super::Tap: super::super::tap::__ridl_face::__RidlFace<H::Encoding>,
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
/// A panel with a stream of its own next to two widgets.
///
///The generated interaction face of interface `Panel`.
#[allow(clippy::module_inception)]
pub mod panel {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct NoteCorrelation(pub ::ridl_rt::port::Correlation);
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
    ///The consumer face of interface `Panel`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, in scope through `prelude`.
    pub struct Client<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: ::core::cell::RefCell<P>,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > Client<P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        /// Reads `count` notes.
        ///
        /// Sends query `note` and returns its future, which resolves to the reply stream, `NoteStream`, once the first element or the end of the stream arrived. The call is sent when this method runs, not when the future is first polled. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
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
        pub fn note(&mut self, count: super::Level) -> NoteCall<'_, P> {
            let __arg = count;
            let deadline = <super::PanelNote as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.get_mut().now().0.saturating_add(max.0),
                ));
            let phase = match send_note(self.port.get_mut(), self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            self.port.get_mut(),
                            correlation.0,
                            deadline,
                        );
                    }
                    NotePhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => NotePhase::Unsent(__arg),
                Err(error) => NotePhase::Failed(error),
            };
            NoteCall {
                port: Some(self.port.get_mut()),
                iface: self.iface,
                phase,
                deadline,
            }
        }
        ///The number of instances of nested member `widgets`.
        pub const WIDGETS: ::core::primitive::usize = 2;
        /// The widgets.
        ///
        ///Returns a view of instance `index` of nested member `widgets`, or `None` when `index` is `Self::WIDGETS` or more. The view is the nested interface's client over this client's port, which it borrows for the length of each port call, and it reads, subscribes and calls under the instance's interface number. Several views may be open at the same time.
        pub fn widgets(
            &self,
            index: ::core::primitive::usize,
        ) -> ::core::option::Option<
            super::widget::Client<::ridl_rt::port::Borrowed<'_, P>>,
        > {
            const ROWS: [::core::primitive::usize; 2] = [0, 1];
            if index >= Self::WIDGETS {
                return ::core::option::Option::None;
            }
            let number = <super::Panel as ::ridl_rt::contract::Interface>::NESTED[ROWS[index]]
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
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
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
            Client {
                port: ::core::cell::RefCell::new(port),
                iface: <super::Panel as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {
        type Interface = super::Panel;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<P::Encoding>,
    {}
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum StreamState {
        First(usize),
        Open,
        Refused(::ridl_rt::error::CallError),
        Stopped,
        Done,
    }
    ///The future of query `note`, returned by `Client::note`. It resolves to `NoteStream`, the reply stream, once its first element or its end arrived; to `ClientError::Send` when the call was not sent, including `SendError::Busy` when no slot was free within the call's bound; and to the outcome the provider settled when it failed the call before any element. Once the call was sent, the future resolves only to what the port returns: it hands the call's deadline to the port with `Caller::expire_at` when it sends, and the port decides when the call is lost and which expired outcome it then returns. A first chunk that is no legal element resolves it to the stream, which yields the refusal, `Transport::Corrupt`, as its one error. Each poll registers its interest, reads the port once, and returns. Dropping the future while it waits calls `Caller::forget` on the call, which interrupts the stream; a future that resolved to an error has already done so, and one that resolved to the stream handed the call to it. Polling it again after it resolved panics.
    #[must_use = "the query was sent, or waits for a slot; its stream is taken only when the future is polled"]
    pub struct NoteCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: ::core::option::Option<&'a mut P>,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: NotePhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum NotePhase {
        Unsent(super::Level),
        Waiting(NoteCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > NoteCall<'_, P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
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
                None => panic!("`NoteCall` polled after completion"),
            }
        }
    }
    impl<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for NoteCall<'a, P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<
            NoteStream<'a, P>,
            ::ridl_rt::error::ClientError,
        >;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, NotePhase::Done) {
                    NotePhase::Done => panic!("`NoteCall` polled after completion"),
                    NotePhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    NotePhase::Unsent(__arg) => {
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
                        match send_note(port, iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = deadline {
                                    port.expire_at(correlation.0, deadline);
                                }
                                this.phase = NotePhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = NotePhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    NotePhase::Waiting(correlation) => {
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
                                this.phase = NotePhase::Waiting(correlation);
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
                            None => panic!("`NoteCall` polled after completion"),
                        };
                        return ::core::task::Poll::Ready(
                            Ok(NoteStream {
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
    > ::core::ops::Drop for NoteCall<'_, P> {
        fn drop(&mut self) {
            if let (Some(port), NotePhase::Waiting(correlation)) = (
                &mut self.port,
                &self.phase,
            ) {
                port.forget(correlation.0);
            }
        }
    }
    ///The reply stream of query `note`, which `NoteCall` resolves to. `poll_next` is the pull API, the whole face on a target without `std`: it registers the stream's interest, pulls one chunk, and verifies and decodes it as one element; `next` awaits it. An element that fails its check refuses the stream with `Contract::InvalidValue`, and a chunk that is no well-formed element, or longer than any legal one, refuses it with `Transport::Corrupt`: the stream is aborted with that outcome, which the provider reads from its next push, and the refusal is the one error the stream yields; the call is kept until the stream is dropped. A stream the provider stopped yields its outcome, `Transport::Interrupted` for a stop on purpose, as its one error, and the call is forgotten at once, as it is after the end. After the end or an error every later `poll_next` is `Ready(None)`. Dropping the stream forgets the call, once, unless the end or the provider's failure already did; before the end that interrupts the stream (ridl §12).
    #[must_use = "dropping the stream before its end interrupts it"]
    pub struct NoteStream<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    >
    where
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        port: &'a mut P,
        correlation: NoteCorrelation,
        buffer: <super::Reading as ::ridl_rt::payload::Payload<P::Encoding>>::Buffer,
        state: StreamState,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
            + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > NoteStream<'_, P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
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
    > ::core::ops::Drop for NoteStream<'_, P>
    where
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn drop(&mut self) {
            if self.state != StreamState::Done {
                self.port.forget(self.correlation.0);
            }
        }
    }
    pub(crate) fn send_note<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        count: &super::Level,
    ) -> ::core::result::Result<NoteCorrelation, ::ridl_rt::port::SendError>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = count;
        <super::PanelNote as ::ridl_rt::contract::Query>::require(__arg)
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
            .map(NoteCorrelation)
    }
    /// What an application implements to serve interface `Panel`'s calls.
    ///
    /// An argument is taken by reference because `serve` reads it again when it evaluates a query's `ensure` clauses.
    ///
    /// The calls of an instance of a nested member are served by the provider the member's accessor returns, which implements the nested interface's own `Provider`.
    pub trait Provider {
        ///The source of query `note`'s reply stream, which `serve` polls for each `Reading` it sends.
        type Note: ::ridl_rt::face::Source<Item = super::Reading>;
        /// Reads `count` notes.
        ///
        ///Serves query `note`, whose reply is a stream of `Reading`: it returns the source `serve` drives. `serve` polls the source at most once per poll of its own, and only while the stream's window has room; it checks each element against its type before it is sent and ends the stream with `Contract::InvalidValue` on the first one that fails, sends `Ready(None)` as the end of the stream, and an `Interrupted` as `Transport::Interrupted`. The source is dropped once the stream ended, failed, or the caller stopped reading it. `ensure` clauses are not evaluated on a streamed reply.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `count`
        ///   - range 0 ..= 100
        fn note(&mut self, count: &super::Level) -> Self::Note;
        ///The provider of the instances of nested member `widgets`.
        type Widgets: super::widget::Provider;
        /// The widgets.
        ///
        ///Returns the provider of instance `index` of nested member `widgets`, which serves the commands and queries of that instance. `serve` calls it only with an `index` below 2, the member's count.
        fn widgets(&mut self, index: ::core::primitive::usize) -> &mut Self::Widgets;
    }
    impl<H, P> Streams<H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::StreamHandler + ::ridl_rt::port::Wakeable,
        P: Provider,
        super::Panel: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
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
                            match <super::PanelNote as ::ridl_rt::contract::Query>::require(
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
                                    if streams.note.is_some() {
                                        h.settle(
                                            claim.id,
                                            Err(
                                                ::ridl_rt::error::CallError::Transport(
                                                    ::ridl_rt::error::Transport::Busy,
                                                ),
                                            ),
                                        )
                                    } else {
                                        streams.note = Some(
                                            __ridl_boxed(|| StreamSlot {
                                                claim: claim.id,
                                                source: Provider::note(&mut *p, &__arg),
                                                buffer: <super::Reading as ::ridl_rt::payload::Payload<
                                                    H::Encoding,
                                                >>::BUFFER,
                                                held: None,
                                            }),
                                        );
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
            + ::ridl_rt::port::StreamHandler + ::ridl_rt::port::Wakeable,
        P: Provider,
        super::Panel: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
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
                        streams.claim(h, p, &claim, buf)
                    } else if let ::core::option::Option::Some(index) = [0, 1]
                        .iter()
                        .position(|&row| {
                            <super::Panel as ::ridl_rt::contract::Interface>::NESTED[row]
                                .number == claim.iface
                        })
                    {
                        <super::Widget as super::widget::__ridl_face::__RidlFace<
                            H::Encoding,
                        >>::streams_claim::<
                            H,
                            P::Widgets,
                        >(
                            &mut streams.widgets[index],
                            h,
                            <P as Provider>::widgets(p, index),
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
    type __RidlSlot<S> = ::core::option::Option<::std::boxed::Box<S>>;
    #[inline(never)]
    fn __ridl_boxed<S>(make: impl ::core::ops::FnOnce() -> S) -> ::std::boxed::Box<S> {
        ::std::boxed::Box::new(make())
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
    pub(crate) mod __ridl_streams {
        use super::*;
        pub struct Streams<H, P>
        where
            H: ::ridl_rt::port::Encoded,
            H: ::ridl_rt::port::Handler + ::ridl_rt::port::Wakeable
                + ::ridl_rt::port::StreamHandler,
            P: Provider,
            super::super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                H::Encoding,
            >,
        {
            pub(super) __started: bool,
            pub(super) __port: ::core::marker::PhantomData<H>,
            pub(super) note: __RidlSlot<
                StreamSlot<P::Note, ElementBuffer<H, super::super::Reading>>,
            >,
            pub(super) widgets: [<super::super::Widget as super::super::widget::__ridl_face::__RidlFace<
                H::Encoding,
            >>::Streams<H, P::Widgets>; 2],
        }
    }
    use __ridl_streams::Streams;
    fn drive_stream<H, T, S>(
        h: &mut H,
        slot: &mut __RidlSlot<StreamSlot<S, ElementBuffer<H, T>>>,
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
        super::Panel: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        pub(crate) fn new() -> Self {
            Streams {
                __started: false,
                __port: ::core::marker::PhantomData,
                note: None,
                widgets: ::core::array::from_fn(|_| <super::Widget as super::widget::__ridl_face::__RidlFace<
                    H::Encoding,
                >>::streams_new::<H, P::Widgets>()),
            }
        }
        pub(crate) fn take_started(&mut self) -> bool {
            let mut started = ::core::mem::take(&mut self.__started);
            for streams in &mut self.widgets {
                started
                    |= <super::Widget as super::widget::__ridl_face::__RidlFace<
                        H::Encoding,
                    >>::streams_take_started::<H, P::Widgets>(streams);
            }
            started
        }
        pub(crate) fn stop(&mut self, h: &mut H) {
            if let Some(stream) = self.note.take() {
                let _ = h
                    .abort_claim(
                        stream.claim,
                        ::ridl_rt::port::REPLY_STREAM,
                        ::ridl_rt::error::CallError::Transport(
                            ::ridl_rt::error::Transport::Interrupted,
                        ),
                    );
            }
            for streams in &mut self.widgets {
                <super::Widget as super::widget::__ridl_face::__RidlFace<
                    H::Encoding,
                >>::streams_stop::<H, P::Widgets>(streams, h);
            }
        }
    }
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > Streams<H, P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        pub(crate) fn drive(
            &mut self,
            h: &mut H,
            p: &mut P,
            cx: &mut ::core::task::Context<'_>,
            budget: &mut usize,
        ) -> bool {
            let mut again = false;
            if let Some(stream) = self.note.as_ref() {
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
                    self.note = None;
                }
            }
            again
                |= drive_stream::<
                    H,
                    super::Reading,
                    P::Note,
                >(h, &mut self.note, cx, budget);
            for (index, streams) in self.widgets.iter_mut().enumerate() {
                let mut instance_budget = SERVE_BUDGET;
                again
                    |= <super::Widget as super::widget::__ridl_face::__RidlFace<
                        H::Encoding,
                    >>::streams_drive::<
                        H,
                        P::Widgets,
                    >(
                        streams,
                        h,
                        <P as Provider>::widgets(&mut *p, index),
                        cx,
                        &mut instance_budget,
                    );
            }
            again
        }
    }
    /// Serves interface `Panel`'s commands and queries with `p`, over the handler port `h`, and returns the future that does the serving. `Handler::serve` is called with the interface's command and query ordinals when this function runs; a refusal is a future that is ready with `ProviderError::Serve`. Each poll of the future registers its interest in the interface's claims, then takes and settles the claims the handler has, at most 32 in one poll, so that one poll does not hold a single-threaded executor while callers keep sending. A poll that took 32 claims wakes the future's waker and is `Pending`, so the executor polls it again after other tasks have run; a poll that found no claim left before 32 is `Pending`, and wakes the future only when a stream it drives may have more to send or was started by that poll. Under `ridl_rt::task::noop_waker` that wake is discarded, so a frame loop that polls the future once per frame settles at most 32 claims per frame; a frame loop that polls with `ridl_rt::task::flag_waker` polls again while its flag was set, up to the loop's own limit of polls per frame. The future resolves only when the handler port fails, to `ProviderError::Claim`; every claim settled before the failure stays settled. `h` is held by value and `p` by `&mut` until the future is dropped.
    ///
    /// # Panics
    ///
    /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before `Handler::serve` is called. A program that must not panic makes the same comparison first, `h.catalog() == <Panel as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Panel` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
    ///
    /// # Nested members
    ///
    /// `Handler::serve` is also called under the number of each instance of nested member `widgets`, with the nested interface's command and query ordinals, and each poll registers its interest in the claims of each of those numbers. A claim under an instance's number is served by the provider that the member's accessor on `Provider` returns for that instance, as the nested interface's own `serve` would serve it. A refusal of any of those calls is a future that is ready with `ProviderError::Serve`: the calls stop at the first refusal, and the numbers served before it stay registered with the handler, because `Handler` has no call that withdraws a number. Each instance of a nested member whose interface has a stream member or an upload runs its own streams: the same member of two instances runs at the same time, and a second call of a member of one instance that still runs is settled `Transport::Busy`. Each poll first drives the streams of the interface's own members, then those of each instance in the member's order, then takes claims. The own streams and the claims share the budget of the poll; each instance is driven under a budget of 32 of its own, so the streams of the instances before it cannot starve it or the claims. Dropping the future interrupts the streams of every instance.
    ///
    /// # Streamed replies
    ///
    /// A query whose reply is a stream is served from the source its `Provider` method returns, once the arguments and the `require` clauses pass. Each poll of the future first drives every stream it holds, then takes claims: a stream whose last element found the window full pushes that element again, after it registered its interest in the stream, and polls its source only once the element was taken; otherwise the source is polled once, which counts as one of the 32 claims of the poll. An element is encoded into the buffer of its running stream and checked against its type before it is pushed; one that fails stops the stream with `Contract::InvalidValue` and is not sent. `Ready(None)` ends the stream, and the claim is settled `Ok`; `Ready(Some(Err(Interrupted)))` stops it with `Transport::Interrupted`; a push above the member's limit (`PushError::TooLarge`) stops it with `Transport::Interrupted`; a push the caller refused or stopped reading (`PushError::Failed`) ends the claim. The source is dropped once its stream ended or stopped. The buffer of a stream is allocated when the stream starts and freed when the source is dropped. The future drives one stream per member at a time: a call of a member whose stream is still running is settled `Transport::Busy`. Before driving a source, the future registers with `wake_on_claim_forget` and queries `claim_forget`. A reported forget drops the source without polling it and frees the member. A runtime using the provided defaults reports no forget; there a pending source keeps the member busy until its next push fails. Dropping the future stops every stream it still drives with `Transport::Interrupted` and drops its source.
    #[track_caller]
    pub fn serve<H, P>(mut h: H, p: &mut P) -> Serve<'_, H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
        super::Panel: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        check_catalog(::ridl_rt::port::Attached::catalog(&h));
        let state = match h
            .serve(
                <super::Panel as ::ridl_rt::contract::Interface>::NUMBER,
                &[::ridl_rt::contract::Ordinal(1u32)],
            )
            .and_then(|()| {
                h
                    .serve(
                        <super::Panel as ::ridl_rt::contract::Interface>::NESTED[0]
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
                        <super::Panel as ::ridl_rt::contract::Interface>::NESTED[1]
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
            buf: <super::Panel as ::ridl_rt::contract::Sizes<H::Encoding>>::CLAIM_BUFFER,
            state,
            streams: Streams::new(),
        }
    }
    ///The future `serve` returns over interface `Panel`. It holds the handler, the provider, and the claim buffer of `<Panel as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the encoding the handler port carries. It never resolves to `Ok`, and polling it again after it resolved panics.
    #[must_use = "claims are served only while the future is polled"]
    pub struct Serve<
        'a,
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    >
    where
        super::Panel: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        handler: H,
        provider: &'a mut P,
        buf: <super::Panel as ::ridl_rt::contract::Sizes<H::Encoding>>::ClaimBuffer,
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
        super::Panel: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {}
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
        P: Provider,
    > ::core::future::Future for Serve<'_, H, P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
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
                    this.handler
                        .wake_on(
                            ::ridl_rt::port::Interest::Claim(
                                <super::Panel as ::ridl_rt::contract::Interface>::NESTED[1]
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
        super::Panel: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Widget: super::widget::__ridl_face::__RidlFace<H::Encoding>,
    {
        fn drop(&mut self) {
            self.streams.stop(&mut self.handler);
        }
    }
    pub(crate) mod __ridl_face {
        pub trait __RidlFace<E: ::ridl_rt::encoding::Encoding> {}
    }
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Panel
    where
        super::Panel: ::ridl_rt::contract::Sizes<E>,
        super::Level: ::ridl_rt::payload::Payload<E>,
        super::Reading: ::ridl_rt::payload::Payload<E>,
    {}
    ///The traits a consumer of interface `Panel`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `with_timeout`, `set_timeout` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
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
        ///The blocking consumer face of interface `Panel`: the async `Client` with a timeout, over the same ports. Every call is `ridl_rt::task::block_on` over the async call's future, so a call parks the calling thread until its outcome or this client's timeout. The port measures the bound of a sent call and ends the call with the expired outcome when it decides that the call is lost; a runtime that also wakes the waiter then ends a blocking call with no client timeout. `ridl-loopback` expires a call only when it is read and wakes nobody when its clock is advanced, so over it a call that no provider serves returns only at this client's timeout. The timeout is `None` until `with_timeout` or `set_timeout` sets it, and with none a call returns only with its outcome, or with the expired outcome of a port that decides the call is lost and wakes the waiter. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `with_timeout` and `set_timeout` are `ridl_rt::face::Timeout`'s, all in scope through the parent module's `prelude`.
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
            super::super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            /// The widgets.
            ///
            ///Returns a view of instance `index` of nested member `widgets`, as `super::Client::widgets` does, or `None` when `index` is `super::Client::WIDGETS` or more. The view is the nested interface's blocking client, with this client's timeout.
            pub fn widgets(
                &self,
                index: ::core::primitive::usize,
            ) -> ::core::option::Option<
                super::super::widget::blocking::Client<::ridl_rt::port::Borrowed<'_, P>>,
            > {
                super::Client::widgets(&self.inner, index)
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
            super::super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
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
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Face for Client<P>
        where
            super::super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Widget: super::super::widget::__ridl_face::__RidlFace<
                P::Encoding,
            >,
        {
            type Interface = super::super::Panel;
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::StreamCaller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::ConsumerFace for Client<P>
        where
            super::super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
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
            super::super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Reading: ::ridl_rt::payload::Payload<P::Encoding>,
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
                + ::ridl_rt::port::Wakeable + ::ridl_rt::port::StreamHandler,
            P: super::Provider,
            super::super::Panel: ::ridl_rt::contract::Sizes<H::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Reading: ::ridl_rt::payload::Payload<H::Encoding>,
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
