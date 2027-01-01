/// Cabin temperature, in degrees.
///
/// # Rules
///
/// - range -40 ..= 85
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(transparent)]
pub struct Temperature(::core::primitive::i64);
impl Temperature {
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
        if value < -40 {
            return ::core::result::Result::Err(::ridl_rt::payload::Violation {
                type_name: ::core::option::Option::Some("Temperature"),
                rule: ::ridl_rt::payload::Rule::Range,
            });
        }
        if value > 85 {
            return ::core::result::Result::Err(::ridl_rt::payload::Violation {
                type_name: ::core::option::Option::Some("Temperature"),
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
impl ::core::convert::TryFrom<::core::primitive::i64> for Temperature {
    type Error = ::ridl_rt::payload::Violation;
    fn try_from(
        value: ::core::primitive::i64,
    ) -> ::core::result::Result<Self, Self::Error> {
        Self::new(value)
    }
}
impl ::core::convert::From<Temperature> for ::core::primitive::i64 {
    fn from(value: Temperature) -> Self {
        value.0
    }
}
#[allow(clippy::derivable_impls)]
impl ::core::default::Default for Temperature {
    fn default() -> Self {
        Temperature::new_unchecked(0)
    }
}
/// A control level.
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
/// A window length, in samples.
///
/// # Rules
///
/// - range 0 ..= 100000
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(transparent)]
pub struct Window(::core::primitive::i64);
impl Window {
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
                type_name: ::core::option::Option::Some("Window"),
                rule: ::ridl_rt::payload::Rule::Range,
            });
        }
        if value > 100000 {
            return ::core::result::Result::Err(::ridl_rt::payload::Violation {
                type_name: ::core::option::Option::Some("Window"),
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
impl ::core::convert::TryFrom<::core::primitive::i64> for Window {
    type Error = ::ridl_rt::payload::Violation;
    fn try_from(
        value: ::core::primitive::i64,
    ) -> ::core::result::Result<Self, Self::Error> {
        Self::new(value)
    }
}
impl ::core::convert::From<Window> for ::core::primitive::i64 {
    fn from(value: Window) -> Self {
        value.0
    }
}
#[allow(clippy::derivable_impls)]
impl ::core::default::Default for Window {
    fn default() -> Self {
        Window::new_unchecked(0)
    }
}
/// An averaged reading.
///
/// # Rules
///
/// - range 0 ..= 1000
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(transparent)]
pub struct Average(::core::primitive::i64);
impl Average {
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
                type_name: ::core::option::Option::Some("Average"),
                rule: ::ridl_rt::payload::Rule::Range,
            });
        }
        if value > 1000 {
            return ::core::result::Result::Err(::ridl_rt::payload::Violation {
                type_name: ::core::option::Option::Some("Average"),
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
impl ::core::convert::TryFrom<::core::primitive::i64> for Average {
    type Error = ::ridl_rt::payload::Violation;
    fn try_from(
        value: ::core::primitive::i64,
    ) -> ::core::result::Result<Self, Self::Error> {
        Self::new(value)
    }
}
impl ::core::convert::From<Average> for ::core::primitive::i64 {
    fn from(value: Average) -> Self {
        value.0
    }
}
#[allow(clippy::derivable_impls)]
impl ::core::default::Default for Average {
    fn default() -> Self {
        Average::new_unchecked(0)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i64)]
pub enum Health {
    Ok = 0,
    Warn = 1,
    Fail = 2,
}
impl ::core::convert::TryFrom<::core::primitive::i64> for Health {
    type Error = ::ridl_rt::payload::Violation;
    fn try_from(
        value: ::core::primitive::i64,
    ) -> ::core::result::Result<Self, ::ridl_rt::payload::Violation> {
        match value {
            0 => ::core::result::Result::Ok(Self::Ok),
            1 => ::core::result::Result::Ok(Self::Warn),
            2 => ::core::result::Result::Ok(Self::Fail),
            _ => {
                ::core::result::Result::Err(::ridl_rt::payload::Violation {
                    type_name: ::core::option::Option::Some("Health"),
                    rule: ::ridl_rt::payload::Rule::Variant,
                })
            }
        }
    }
}
impl ::core::convert::From<Health> for ::core::primitive::i64 {
    fn from(value: Health) -> Self {
        value as ::core::primitive::i64
    }
}
#[allow(clippy::derivable_impls)]
impl ::core::default::Default for Health {
    fn default() -> Self {
        Health::Ok
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Warning {
    /// # Rules
    ///
    /// - range 0 ..= 100
    pub code: Level,
    pub health: Health,
}
#[allow(clippy::derivable_impls)]
impl ::core::default::Default for Warning {
    fn default() -> Self {
        Warning {
            code: <Level as ::core::default::Default>::default(),
            health: <Health as ::core::default::Default>::default(),
        }
    }
}
/// A tag on a log entry.
///
/// # Rules
///
/// - length 1 ..= 16
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct Tag(::std::string::String);
impl Tag {
    /// Constructs the value, or returns an error when the value breaks a
    /// constraint that the generated code checks.
    pub fn new(
        value: ::std::string::String,
    ) -> ::core::result::Result<Self, ::ridl_rt::payload::Violation> {
        Self::check(&value)?;
        ::core::result::Result::Ok(Self::new_unchecked(value))
    }
    pub(crate) fn check(
        value: &::core::primitive::str,
    ) -> ::core::result::Result<(), ::ridl_rt::payload::Violation> {
        if (value.chars().count() as ::core::primitive::u64) < 1 {
            return ::core::result::Result::Err(::ridl_rt::payload::Violation {
                type_name: ::core::option::Option::Some("Tag"),
                rule: ::ridl_rt::payload::Rule::Length,
            });
        }
        if (value.chars().count() as ::core::primitive::u64) > 16 {
            return ::core::result::Result::Err(::ridl_rt::payload::Violation {
                type_name: ::core::option::Option::Some("Tag"),
                rule: ::ridl_rt::payload::Rule::Length,
            });
        }
        ::core::result::Result::Ok(())
    }
    /// Constructs the value without checking its constraints.
    ///
    /// Safe: nothing here relies on the invariant for memory
    /// soundness. Use it only for a value already known to satisfy
    /// the contract.
    pub const fn new_unchecked(value: ::std::string::String) -> Self {
        Self(value)
    }
    pub fn get(&self) -> &::core::primitive::str {
        &self.0
    }
    pub fn into_inner(self) -> ::std::string::String {
        self.0
    }
}
impl ::core::convert::TryFrom<::std::string::String> for Tag {
    type Error = ::ridl_rt::payload::Violation;
    fn try_from(
        value: ::std::string::String,
    ) -> ::core::result::Result<Self, Self::Error> {
        Self::new(value)
    }
}
impl ::core::convert::From<Tag> for ::std::string::String {
    fn from(value: Tag) -> Self {
        value.0
    }
}
/// A log of recent levels.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Log {
    /// # Rules
    ///
    /// - count 2 ..= 8
    pub samples: ::std::vec::Vec<Window>,
    /// # Rules
    ///
    /// - length 1 ..= 16
    pub note: ::core::option::Option<Tag>,
}
#[allow(clippy::derivable_impls)]
impl ::core::default::Default for Log {
    fn default() -> Self {
        Log {
            samples: (0..2)
                .map(|_| <Window as ::core::default::Default>::default())
                .collect(),
            note: ::core::option::Option::None,
        }
    }
}
/// A count of levels by tag.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Tally {
    /// # Rules
    ///
    /// - count 0 ..= 3
    pub entries: ::std::vec::Vec<(Tag, Level)>,
}
#[allow(clippy::derivable_impls)]
impl ::core::default::Default for Tally {
    fn default() -> Self {
        Tally {
            entries: ::std::vec::Vec::new(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InlinePayload {
    /// # Rules
    ///
    /// - length 8
    pub text: ::std::string::String,
    /// # Rules
    ///
    /// - length 2 ..= 4
    pub data: ::std::vec::Vec<::core::primitive::u8>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ValveSetBothParams {
    pub level: Level,
    pub window: Window,
}
#[allow(clippy::derivable_impls)]
impl ::core::default::Default for ValveSetBothParams {
    fn default() -> Self {
        ValveSetBothParams {
            level: <Level as ::core::default::Default>::default(),
            window: <Window as ::core::default::Default>::default(),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ValveStatusParams {}
#[allow(clippy::derivable_impls)]
impl ::core::default::Default for ValveStatusParams {
    fn default() -> Self {
        ValveStatusParams {}
    }
}
/// A `Temperature` value in FlatBuffers bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(deprecated)]
pub struct TemperatureFbView<'a> {
    pub(crate) buf: &'a [::core::primitive::u8],
    pub(crate) table: ::core::primitive::usize,
}
#[allow(deprecated)]
impl<'a> ::ridl_rt::payload::View<'a> for TemperatureFbView<'a> {
    fn bytes(&self) -> &'a [::core::primitive::u8] {
        self.buf
    }
}
#[allow(deprecated)]
impl<'a> TemperatureFbView<'a> {
    /// The value the bytes hold. `Temperature` is one value, so this decodes it rather than borrowing it, which costs one read.
    pub fn value(&self) -> Temperature {
        __ridl_fb_decode_Temperature(self.buf, self.table)
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_encode_Temperature(
    value: &Temperature,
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
                    ::ridl_rt::flatbuffers::Field::I8(__s.get() as ::core::primitive::i8)
                },
            },
        ];
        builder.push_table(5usize, 4usize, 1u16, &__box)?
    })
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_verify_Temperature(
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
        let __raw = ::ridl_rt::flatbuffers::read_i8(buf, __p)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        Temperature::check(&(::core::primitive::i64::from(__raw)))
            .map_err(::ridl_rt::payload::VerifyError::Contract)?;
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_decode_Temperature(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> Temperature {
    match ::ridl_rt::flatbuffers::field(buf, table, 0u16, 1usize) {
        ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
            Temperature::new_unchecked(
                ::core::primitive::i64::from(
                    ::ridl_rt::flatbuffers::read_i8(buf, __p).unwrap_or(0i8),
                ),
            )
        }
        _ => Temperature::new_unchecked(0i64),
    }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for Temperature {
    /// The largest FlatBuffers buffer any legal `Temperature` encodes to: 43 bytes.
    const MAX_SIZE: ::core::primitive::usize = 43usize;
    type Buffer = [::core::primitive::u8; 43usize];
    const BUFFER: Self::Buffer = [0u8; 43usize];
    type View<'a> = TemperatureFbView<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, TemperatureFbView<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let mut builder = ::ridl_rt::flatbuffers::Builder::new(out);
        let __root = __ridl_fb_encode_Temperature(self, &mut builder)?;
        let bytes = builder.finish(__root, 8usize)?;
        let table = ::ridl_rt::flatbuffers::root(bytes).unwrap_or(0usize);
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: TemperatureFbView {
                buf: bytes,
                table,
            },
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<TemperatureFbView<'_>, ::ridl_rt::payload::VerifyError> {
        let table = ::ridl_rt::flatbuffers::root(buf)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        __ridl_fb_verify_Temperature(buf, table)?;
        ::core::result::Result::Ok(TemperatureFbView { buf, table })
    }
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::FlatBuffers>,
    ) -> Self {
        let __view = r.view();
        __ridl_fb_decode_Temperature(__view.buf, __view.table)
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
/// A `Window` value in FlatBuffers bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(deprecated)]
pub struct WindowFbView<'a> {
    pub(crate) buf: &'a [::core::primitive::u8],
    pub(crate) table: ::core::primitive::usize,
}
#[allow(deprecated)]
impl<'a> ::ridl_rt::payload::View<'a> for WindowFbView<'a> {
    fn bytes(&self) -> &'a [::core::primitive::u8] {
        self.buf
    }
}
#[allow(deprecated)]
impl<'a> WindowFbView<'a> {
    /// The value the bytes hold. `Window` is one value, so this decodes it rather than borrowing it, which costs one read.
    pub fn value(&self) -> Window {
        __ridl_fb_decode_Window(self.buf, self.table)
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_encode_Window(
    value: &Window,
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
                    ::ridl_rt::flatbuffers::Field::U32(
                        __s.get() as ::core::primitive::u32,
                    )
                },
            },
        ];
        builder.push_table(8usize, 4usize, 1u16, &__box)?
    })
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_verify_Window(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    if let ::core::option::Option::Some(__p) = ::ridl_rt::flatbuffers::field(
            buf,
            table,
            0u16,
            4usize,
        )
        .map_err(::ridl_rt::payload::VerifyError::Structure)?
    {
        let __raw = ::ridl_rt::flatbuffers::read_u32(buf, __p)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        Window::check(&(::core::primitive::i64::from(__raw)))
            .map_err(::ridl_rt::payload::VerifyError::Contract)?;
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_decode_Window(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> Window {
    match ::ridl_rt::flatbuffers::field(buf, table, 0u16, 4usize) {
        ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
            Window::new_unchecked(
                ::core::primitive::i64::from(
                    ::ridl_rt::flatbuffers::read_u32(buf, __p).unwrap_or(0u32),
                ),
            )
        }
        _ => Window::new_unchecked(0i64),
    }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for Window {
    /// The largest FlatBuffers buffer any legal `Window` encodes to: 46 bytes.
    const MAX_SIZE: ::core::primitive::usize = 46usize;
    type Buffer = [::core::primitive::u8; 46usize];
    const BUFFER: Self::Buffer = [0u8; 46usize];
    type View<'a> = WindowFbView<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, WindowFbView<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let mut builder = ::ridl_rt::flatbuffers::Builder::new(out);
        let __root = __ridl_fb_encode_Window(self, &mut builder)?;
        let bytes = builder.finish(__root, 8usize)?;
        let table = ::ridl_rt::flatbuffers::root(bytes).unwrap_or(0usize);
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: WindowFbView { buf: bytes, table },
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<WindowFbView<'_>, ::ridl_rt::payload::VerifyError> {
        let table = ::ridl_rt::flatbuffers::root(buf)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        __ridl_fb_verify_Window(buf, table)?;
        ::core::result::Result::Ok(WindowFbView { buf, table })
    }
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::FlatBuffers>,
    ) -> Self {
        let __view = r.view();
        __ridl_fb_decode_Window(__view.buf, __view.table)
    }
}
/// A `Average` value in FlatBuffers bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(deprecated)]
pub struct AverageFbView<'a> {
    pub(crate) buf: &'a [::core::primitive::u8],
    pub(crate) table: ::core::primitive::usize,
}
#[allow(deprecated)]
impl<'a> ::ridl_rt::payload::View<'a> for AverageFbView<'a> {
    fn bytes(&self) -> &'a [::core::primitive::u8] {
        self.buf
    }
}
#[allow(deprecated)]
impl<'a> AverageFbView<'a> {
    /// The value the bytes hold. `Average` is one value, so this decodes it rather than borrowing it, which costs one read.
    pub fn value(&self) -> Average {
        __ridl_fb_decode_Average(self.buf, self.table)
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_encode_Average(
    value: &Average,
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
                    ::ridl_rt::flatbuffers::Field::U16(
                        __s.get() as ::core::primitive::u16,
                    )
                },
            },
        ];
        builder.push_table(6usize, 4usize, 1u16, &__box)?
    })
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_verify_Average(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    if let ::core::option::Option::Some(__p) = ::ridl_rt::flatbuffers::field(
            buf,
            table,
            0u16,
            2usize,
        )
        .map_err(::ridl_rt::payload::VerifyError::Structure)?
    {
        let __raw = ::ridl_rt::flatbuffers::read_u16(buf, __p)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        Average::check(&(::core::primitive::i64::from(__raw)))
            .map_err(::ridl_rt::payload::VerifyError::Contract)?;
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_decode_Average(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> Average {
    match ::ridl_rt::flatbuffers::field(buf, table, 0u16, 2usize) {
        ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
            Average::new_unchecked(
                ::core::primitive::i64::from(
                    ::ridl_rt::flatbuffers::read_u16(buf, __p).unwrap_or(0u16),
                ),
            )
        }
        _ => Average::new_unchecked(0i64),
    }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for Average {
    /// The largest FlatBuffers buffer any legal `Average` encodes to: 44 bytes.
    const MAX_SIZE: ::core::primitive::usize = 44usize;
    type Buffer = [::core::primitive::u8; 44usize];
    const BUFFER: Self::Buffer = [0u8; 44usize];
    type View<'a> = AverageFbView<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, AverageFbView<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let mut builder = ::ridl_rt::flatbuffers::Builder::new(out);
        let __root = __ridl_fb_encode_Average(self, &mut builder)?;
        let bytes = builder.finish(__root, 8usize)?;
        let table = ::ridl_rt::flatbuffers::root(bytes).unwrap_or(0usize);
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: AverageFbView { buf: bytes, table },
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<AverageFbView<'_>, ::ridl_rt::payload::VerifyError> {
        let table = ::ridl_rt::flatbuffers::root(buf)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        __ridl_fb_verify_Average(buf, table)?;
        ::core::result::Result::Ok(AverageFbView { buf, table })
    }
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::FlatBuffers>,
    ) -> Self {
        let __view = r.view();
        __ridl_fb_decode_Average(__view.buf, __view.table)
    }
}
/// A `Health` value in FlatBuffers bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(deprecated)]
pub struct HealthFbView<'a> {
    pub(crate) buf: &'a [::core::primitive::u8],
    pub(crate) table: ::core::primitive::usize,
}
#[allow(deprecated)]
impl<'a> ::ridl_rt::payload::View<'a> for HealthFbView<'a> {
    fn bytes(&self) -> &'a [::core::primitive::u8] {
        self.buf
    }
}
#[allow(deprecated)]
impl<'a> HealthFbView<'a> {
    /// The value the bytes hold. `Health` is one value, so this decodes it rather than borrowing it, which costs one read.
    pub fn value(&self) -> Health {
        __ridl_fb_decode_Health(self.buf, self.table)
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_encode_Health(
    value: &Health,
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
                    ::ridl_rt::flatbuffers::Field::I32(
                        ::core::primitive::i64::from(__s) as ::core::primitive::i32,
                    )
                },
            },
        ];
        builder.push_table(8usize, 4usize, 1u16, &__box)?
    })
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_verify_Health(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    if let ::core::option::Option::Some(__p) = ::ridl_rt::flatbuffers::field(
            buf,
            table,
            0u16,
            4usize,
        )
        .map_err(::ridl_rt::payload::VerifyError::Structure)?
    {
        let __raw = ::ridl_rt::flatbuffers::read_i32(buf, __p)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        <Health as ::core::convert::TryFrom<
            ::core::primitive::i64,
        >>::try_from(::core::primitive::i64::from(__raw))
            .map_err(::ridl_rt::payload::VerifyError::Contract)?;
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_decode_Health(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> Health {
    match ::ridl_rt::flatbuffers::field(buf, table, 0u16, 4usize) {
        ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
            <Health as ::core::convert::TryFrom<
                ::core::primitive::i64,
            >>::try_from(
                    ::core::primitive::i64::from(
                        ::ridl_rt::flatbuffers::read_i32(buf, __p).unwrap_or(0i32),
                    ),
                )
                .unwrap_or(Health::Ok)
        }
        _ => Health::Ok,
    }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for Health {
    /// The largest FlatBuffers buffer any legal `Health` encodes to: 46 bytes.
    const MAX_SIZE: ::core::primitive::usize = 46usize;
    type Buffer = [::core::primitive::u8; 46usize];
    const BUFFER: Self::Buffer = [0u8; 46usize];
    type View<'a> = HealthFbView<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, HealthFbView<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let mut builder = ::ridl_rt::flatbuffers::Builder::new(out);
        let __root = __ridl_fb_encode_Health(self, &mut builder)?;
        let bytes = builder.finish(__root, 8usize)?;
        let table = ::ridl_rt::flatbuffers::root(bytes).unwrap_or(0usize);
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: HealthFbView { buf: bytes, table },
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<HealthFbView<'_>, ::ridl_rt::payload::VerifyError> {
        let table = ::ridl_rt::flatbuffers::root(buf)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        __ridl_fb_verify_Health(buf, table)?;
        ::core::result::Result::Ok(HealthFbView { buf, table })
    }
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::FlatBuffers>,
    ) -> Self {
        let __view = r.view();
        __ridl_fb_decode_Health(__view.buf, __view.table)
    }
}
/// A `Warning` value in FlatBuffers bytes, read in place without copying it.
///
/// A scalar, a string, a byte sequence and a nested table are
/// read in place and allocate nothing. A union and a collection
/// are decoded on access instead: a union's arms and a
/// collection's elements have no one view type to hand back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(deprecated)]
pub struct WarningFbView<'a> {
    pub(crate) buf: &'a [::core::primitive::u8],
    pub(crate) table: ::core::primitive::usize,
}
#[allow(deprecated)]
impl<'a> ::ridl_rt::payload::View<'a> for WarningFbView<'a> {
    fn bytes(&self) -> &'a [::core::primitive::u8] {
        self.buf
    }
}
#[allow(deprecated)]
impl<'a> WarningFbView<'a> {
    /// Reads `Warning`'s `code` field in place.
    pub fn code(&self) -> Level {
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
    /// Reads `Warning`'s `health` field in place.
    pub fn health(&self) -> Health {
        match ::ridl_rt::flatbuffers::field(self.buf, self.table, 1u16, 4usize) {
            ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
                <Health as ::core::convert::TryFrom<
                    ::core::primitive::i64,
                >>::try_from(
                        ::core::primitive::i64::from(
                            ::ridl_rt::flatbuffers::read_i32(self.buf, __p)
                                .unwrap_or(0i32),
                        ),
                    )
                    .unwrap_or(Health::Ok)
            }
            _ => Health::Ok,
        }
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_encode_Warning(
    value: &Warning,
    builder: &mut ::ridl_rt::flatbuffers::Builder<'_>,
) -> ::core::result::Result<
    ::ridl_rt::flatbuffers::Pos,
    ::ridl_rt::payload::EncodeError,
> {
    let mut __fields = [::ridl_rt::flatbuffers::TableField {
        slot: 0u16,
        offset: 4u16,
        value: ::ridl_rt::flatbuffers::Field::Bool(false),
    }; 2usize];
    let mut __n = 0usize;
    __fields[__n] = ::ridl_rt::flatbuffers::TableField {
        slot: 0u16,
        offset: 4u16,
        value: {
            let __s = value.code;
            ::ridl_rt::flatbuffers::Field::U8(__s.get() as ::core::primitive::u8)
        },
    };
    __n += 1;
    __fields[__n] = ::ridl_rt::flatbuffers::TableField {
        slot: 1u16,
        offset: 8u16,
        value: {
            let __s = value.health;
            ::ridl_rt::flatbuffers::Field::I32(
                ::core::primitive::i64::from(__s) as ::core::primitive::i32,
            )
        },
    };
    __n += 1;
    builder.push_table(12usize, 4usize, 2u16, &__fields[..__n])
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_verify_Warning(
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
            4usize,
        )
        .map_err(::ridl_rt::payload::VerifyError::Structure)?
    {
        let __raw = ::ridl_rt::flatbuffers::read_i32(buf, __p)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        <Health as ::core::convert::TryFrom<
            ::core::primitive::i64,
        >>::try_from(::core::primitive::i64::from(__raw))
            .map_err(::ridl_rt::payload::VerifyError::Contract)?;
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_decode_Warning(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> Warning {
    Warning {
        code: match ::ridl_rt::flatbuffers::field(buf, table, 0u16, 1usize) {
            ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
                Level::new_unchecked(
                    ::core::primitive::i64::from(
                        ::ridl_rt::flatbuffers::read_u8(buf, __p).unwrap_or(0u8),
                    ),
                )
            }
            _ => Level::new_unchecked(0i64),
        },
        health: match ::ridl_rt::flatbuffers::field(buf, table, 1u16, 4usize) {
            ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
                <Health as ::core::convert::TryFrom<
                    ::core::primitive::i64,
                >>::try_from(
                        ::core::primitive::i64::from(
                            ::ridl_rt::flatbuffers::read_i32(buf, __p).unwrap_or(0i32),
                        ),
                    )
                    .unwrap_or(Health::Ok)
            }
            _ => Health::Ok,
        },
    }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for Warning {
    /// The largest FlatBuffers buffer any legal `Warning` encodes to: 56 bytes.
    const MAX_SIZE: ::core::primitive::usize = 56usize;
    type Buffer = [::core::primitive::u8; 56usize];
    const BUFFER: Self::Buffer = [0u8; 56usize];
    type View<'a> = WarningFbView<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, WarningFbView<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let mut builder = ::ridl_rt::flatbuffers::Builder::new(out);
        let __root = __ridl_fb_encode_Warning(self, &mut builder)?;
        let bytes = builder.finish(__root, 8usize)?;
        let table = ::ridl_rt::flatbuffers::root(bytes).unwrap_or(0usize);
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: WarningFbView { buf: bytes, table },
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<WarningFbView<'_>, ::ridl_rt::payload::VerifyError> {
        let table = ::ridl_rt::flatbuffers::root(buf)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        __ridl_fb_verify_Warning(buf, table)?;
        ::core::result::Result::Ok(WarningFbView { buf, table })
    }
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::FlatBuffers>,
    ) -> Self {
        let __view = r.view();
        __ridl_fb_decode_Warning(__view.buf, __view.table)
    }
}
/// A `Tag` value in FlatBuffers bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(deprecated)]
pub struct TagFbView<'a> {
    pub(crate) buf: &'a [::core::primitive::u8],
    pub(crate) table: ::core::primitive::usize,
}
#[allow(deprecated)]
impl<'a> ::ridl_rt::payload::View<'a> for TagFbView<'a> {
    fn bytes(&self) -> &'a [::core::primitive::u8] {
        self.buf
    }
}
#[allow(deprecated)]
impl<'a> TagFbView<'a> {
    /// The value the bytes hold. `Tag` owns its bytes, so this allocates — unlike a struct field of the same type, which a view borrows in place.
    pub fn value(&self) -> Tag {
        __ridl_fb_decode_Tag(self.buf, self.table)
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_encode_Tag(
    value: &Tag,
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
                value: ::ridl_rt::flatbuffers::Field::Offset(
                    builder.push_string(value.get())?,
                ),
            },
        ];
        builder.push_table(8usize, 4usize, 1u16, &__box)?
    })
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_verify_Tag(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    match ::ridl_rt::flatbuffers::field(buf, table, 0u16, 4usize)
        .map_err(::ridl_rt::payload::VerifyError::Structure)?
    {
        ::core::option::Option::Some(__p) => {
            let __s = ::ridl_rt::flatbuffers::string(buf, __p)
                .map_err(::ridl_rt::payload::VerifyError::Structure)?;
            Tag::check(__s).map_err(::ridl_rt::payload::VerifyError::Contract)?;
        }
        ::core::option::Option::None => {
            return ::core::result::Result::Err(
                ::ridl_rt::payload::VerifyError::Structure(
                    ::ridl_rt::payload::Malformed::MissingRequired,
                ),
            );
        }
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_decode_Tag(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> Tag {
    {
        let __p = ::ridl_rt::flatbuffers::field(buf, table, 0u16, 4usize)
            .unwrap_or(::core::option::Option::None)
            .unwrap_or(0usize);
        Tag::new_unchecked(
            ::std::string::String::from(
                ::ridl_rt::flatbuffers::string(buf, __p).unwrap_or(""),
            ),
        )
    }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for Tag {
    /// The largest FlatBuffers buffer any legal `Tag` encodes to: 122 bytes.
    const MAX_SIZE: ::core::primitive::usize = 122usize;
    type Buffer = [::core::primitive::u8; 122usize];
    const BUFFER: Self::Buffer = [0u8; 122usize];
    type View<'a> = TagFbView<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, TagFbView<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let mut builder = ::ridl_rt::flatbuffers::Builder::new(out);
        let __root = __ridl_fb_encode_Tag(self, &mut builder)?;
        let bytes = builder.finish(__root, 8usize)?;
        let table = ::ridl_rt::flatbuffers::root(bytes).unwrap_or(0usize);
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: TagFbView { buf: bytes, table },
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<TagFbView<'_>, ::ridl_rt::payload::VerifyError> {
        let table = ::ridl_rt::flatbuffers::root(buf)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        __ridl_fb_verify_Tag(buf, table)?;
        ::core::result::Result::Ok(TagFbView { buf, table })
    }
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::FlatBuffers>,
    ) -> Self {
        let __view = r.view();
        __ridl_fb_decode_Tag(__view.buf, __view.table)
    }
}
/// A `Log` value in FlatBuffers bytes, read in place without copying it.
///
/// A scalar, a string, a byte sequence and a nested table are
/// read in place and allocate nothing. A union and a collection
/// are decoded on access instead: a union's arms and a
/// collection's elements have no one view type to hand back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(deprecated)]
pub struct LogFbView<'a> {
    pub(crate) buf: &'a [::core::primitive::u8],
    pub(crate) table: ::core::primitive::usize,
}
#[allow(deprecated)]
impl<'a> ::ridl_rt::payload::View<'a> for LogFbView<'a> {
    fn bytes(&self) -> &'a [::core::primitive::u8] {
        self.buf
    }
}
#[allow(deprecated)]
impl<'a> LogFbView<'a> {
    /// Reads `Log`'s `samples` field in place.
    pub fn samples(&self) -> ::std::vec::Vec<Window> {
        let __p = ::ridl_rt::flatbuffers::field(self.buf, self.table, 0u16, 4usize)
            .unwrap_or(::core::option::Option::None)
            .unwrap_or(0usize);
        {
            let __v = ::ridl_rt::flatbuffers::vector(self.buf, __p, 4usize)
                .unwrap_or(::ridl_rt::flatbuffers::Vector {
                    len: 0,
                    first: 0,
                });
            let mut __out = ::std::vec::Vec::with_capacity(__v.len);
            for __i in 0..__v.len {
                let __at = __v.element(__i, 4usize);
                __out
                    .push(
                        Window::new_unchecked(
                            ::core::primitive::i64::from(
                                ::ridl_rt::flatbuffers::read_u32(self.buf, __at)
                                    .unwrap_or(0u32),
                            ),
                        ),
                    );
            }
            __out
        }
    }
    /// Reads `Log`'s `note` field in place.
    pub fn note(&self) -> ::core::option::Option<&'a ::core::primitive::str> {
        match ::ridl_rt::flatbuffers::field(self.buf, self.table, 1u16, 4usize) {
            ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
                ::core::option::Option::Some(
                    ::ridl_rt::flatbuffers::string(self.buf, __p).unwrap_or(""),
                )
            }
            _ => ::core::option::Option::None,
        }
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_encode_Log(
    value: &Log,
    builder: &mut ::ridl_rt::flatbuffers::Builder<'_>,
) -> ::core::result::Result<
    ::ridl_rt::flatbuffers::Pos,
    ::ridl_rt::payload::EncodeError,
> {
    let mut __fields = [::ridl_rt::flatbuffers::TableField {
        slot: 0u16,
        offset: 4u16,
        value: ::ridl_rt::flatbuffers::Field::Bool(false),
    }; 2usize];
    let mut __n = 0usize;
    __fields[__n] = ::ridl_rt::flatbuffers::TableField {
        slot: 0u16,
        offset: 4u16,
        value: ::ridl_rt::flatbuffers::Field::Offset({
            let __c = &value.samples;
            if __c.len() < 2usize || __c.len() > 8usize {
                return ::core::result::Result::Err(
                    ::ridl_rt::payload::EncodeError::Contract(::ridl_rt::payload::Violation {
                        type_name: ::core::option::Option::Some("Log"),
                        rule: ::ridl_rt::payload::Rule::Length,
                    }),
                );
            }
            let mut __bytes: ::std::vec::Vec<::core::primitive::u8> = ::std::vec::Vec::with_capacity(
                __c.len() * 4usize,
            );
            for __e in __c.iter() {
                let __s = *__e;
                let __r = __s.get() as ::core::primitive::u32;
                __bytes.extend_from_slice(&__r.to_le_bytes());
            }
            builder.push_vector(&__bytes, 4usize)?
        }),
    };
    __n += 1;
    if let ::core::option::Option::Some(__v) = &value.note {
        __fields[__n] = ::ridl_rt::flatbuffers::TableField {
            slot: 1u16,
            offset: 8u16,
            value: ::ridl_rt::flatbuffers::Field::Offset(builder.push_string(__v.get())?),
        };
        __n += 1;
    }
    builder.push_table(12usize, 4usize, 2u16, &__fields[..__n])
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_verify_Log(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    match ::ridl_rt::flatbuffers::field(buf, table, 0u16, 4usize)
        .map_err(::ridl_rt::payload::VerifyError::Structure)?
    {
        ::core::option::Option::Some(__p) => {
            let __v = ::ridl_rt::flatbuffers::vector(buf, __p, 4usize)
                .map_err(::ridl_rt::payload::VerifyError::Structure)?;
            if __v.len < 2usize || __v.len > 8usize {
                return ::core::result::Result::Err(
                    ::ridl_rt::payload::VerifyError::Contract(::ridl_rt::payload::Violation {
                        type_name: ::core::option::Option::Some("Log"),
                        rule: ::ridl_rt::payload::Rule::Length,
                    }),
                );
            }
            for __i in 0..__v.len {
                let __at = __v.element(__i, 4usize);
                let __raw = ::ridl_rt::flatbuffers::read_u32(buf, __at)
                    .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                Window::check(&(::core::primitive::i64::from(__raw)))
                    .map_err(::ridl_rt::payload::VerifyError::Contract)?;
            }
        }
        ::core::option::Option::None => {
            return ::core::result::Result::Err(
                ::ridl_rt::payload::VerifyError::Structure(
                    ::ridl_rt::payload::Malformed::MissingRequired,
                ),
            );
        }
    }
    if let ::core::option::Option::Some(__p) = ::ridl_rt::flatbuffers::field(
            buf,
            table,
            1u16,
            4usize,
        )
        .map_err(::ridl_rt::payload::VerifyError::Structure)?
    {
        let __s = ::ridl_rt::flatbuffers::string(buf, __p)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        Tag::check(__s).map_err(::ridl_rt::payload::VerifyError::Contract)?;
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_decode_Log(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> Log {
    Log {
        samples: {
            let __p = ::ridl_rt::flatbuffers::field(buf, table, 0u16, 4usize)
                .unwrap_or(::core::option::Option::None)
                .unwrap_or(0usize);
            {
                let __v = ::ridl_rt::flatbuffers::vector(buf, __p, 4usize)
                    .unwrap_or(::ridl_rt::flatbuffers::Vector {
                        len: 0,
                        first: 0,
                    });
                let mut __out = ::std::vec::Vec::with_capacity(__v.len);
                for __i in 0..__v.len {
                    let __at = __v.element(__i, 4usize);
                    __out
                        .push(
                            Window::new_unchecked(
                                ::core::primitive::i64::from(
                                    ::ridl_rt::flatbuffers::read_u32(buf, __at).unwrap_or(0u32),
                                ),
                            ),
                        );
                }
                __out
            }
        },
        note: match ::ridl_rt::flatbuffers::field(buf, table, 1u16, 4usize) {
            ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
                ::core::option::Option::Some(
                    Tag::new_unchecked(
                        ::std::string::String::from(
                            ::ridl_rt::flatbuffers::string(buf, __p).unwrap_or(""),
                        ),
                    ),
                )
            }
            _ => ::core::option::Option::None,
        },
    }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for Log {
    /// The largest FlatBuffers buffer any legal `Log` encodes to: 178 bytes.
    const MAX_SIZE: ::core::primitive::usize = 178usize;
    type Buffer = [::core::primitive::u8; 178usize];
    const BUFFER: Self::Buffer = [0u8; 178usize];
    type View<'a> = LogFbView<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, LogFbView<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let mut builder = ::ridl_rt::flatbuffers::Builder::new(out);
        let __root = __ridl_fb_encode_Log(self, &mut builder)?;
        let bytes = builder.finish(__root, 8usize)?;
        let table = ::ridl_rt::flatbuffers::root(bytes).unwrap_or(0usize);
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: LogFbView { buf: bytes, table },
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<LogFbView<'_>, ::ridl_rt::payload::VerifyError> {
        let table = ::ridl_rt::flatbuffers::root(buf)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        __ridl_fb_verify_Log(buf, table)?;
        ::core::result::Result::Ok(LogFbView { buf, table })
    }
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::FlatBuffers>,
    ) -> Self {
        let __view = r.view();
        __ridl_fb_decode_Log(__view.buf, __view.table)
    }
}
/// A `Tally` value in FlatBuffers bytes, read in place without copying it.
///
/// A scalar, a string, a byte sequence and a nested table are
/// read in place and allocate nothing. A union and a collection
/// are decoded on access instead: a union's arms and a
/// collection's elements have no one view type to hand back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(deprecated)]
pub struct TallyFbView<'a> {
    pub(crate) buf: &'a [::core::primitive::u8],
    pub(crate) table: ::core::primitive::usize,
}
#[allow(deprecated)]
impl<'a> ::ridl_rt::payload::View<'a> for TallyFbView<'a> {
    fn bytes(&self) -> &'a [::core::primitive::u8] {
        self.buf
    }
}
#[allow(deprecated)]
impl<'a> TallyFbView<'a> {
    /// Reads `Tally`'s `entries` field in place.
    pub fn entries(&self) -> ::std::vec::Vec<(Tag, Level)> {
        let __p = ::ridl_rt::flatbuffers::field(self.buf, self.table, 0u16, 4usize)
            .unwrap_or(::core::option::Option::None)
            .unwrap_or(0usize);
        {
            let __v = ::ridl_rt::flatbuffers::vector(self.buf, __p, 4usize)
                .unwrap_or(::ridl_rt::flatbuffers::Vector {
                    len: 0,
                    first: 0,
                });
            let mut __out = ::std::vec::Vec::with_capacity(__v.len);
            for __i in 0..__v.len {
                let __t = ::ridl_rt::flatbuffers::follow(
                        self.buf,
                        __v.element(__i, 4usize),
                    )
                    .unwrap_or(0usize);
                __out
                    .push((
                        {
                            let __p = ::ridl_rt::flatbuffers::field(
                                    self.buf,
                                    __t,
                                    0u16,
                                    4usize,
                                )
                                .unwrap_or(::core::option::Option::None)
                                .unwrap_or(0usize);
                            Tag::new_unchecked(
                                ::std::string::String::from(
                                    ::ridl_rt::flatbuffers::string(self.buf, __p).unwrap_or(""),
                                ),
                            )
                        },
                        match ::ridl_rt::flatbuffers::field(
                            self.buf,
                            __t,
                            1u16,
                            1usize,
                        ) {
                            ::core::result::Result::Ok(
                                ::core::option::Option::Some(__p),
                            ) => {
                                Level::new_unchecked(
                                    ::core::primitive::i64::from(
                                        ::ridl_rt::flatbuffers::read_u8(self.buf, __p)
                                            .unwrap_or(0u8),
                                    ),
                                )
                            }
                            _ => Level::new_unchecked(0i64),
                        },
                    ));
            }
            __out
        }
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_encode_Tally(
    value: &Tally,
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
        value: ::ridl_rt::flatbuffers::Field::Offset({
            let __c = &value.entries;
            if __c.len() > 3usize {
                return ::core::result::Result::Err(
                    ::ridl_rt::payload::EncodeError::Contract(::ridl_rt::payload::Violation {
                        type_name: ::core::option::Option::Some("Tally"),
                        rule: ::ridl_rt::payload::Rule::Length,
                    }),
                );
            }
            let mut __offsets: ::std::vec::Vec<::ridl_rt::flatbuffers::Pos> = ::std::vec::Vec::with_capacity(
                __c.len(),
            );
            for __e in __c.iter() {
                __offsets
                    .push(
                        {
                            let mut __fields = [::ridl_rt::flatbuffers::TableField {
                                slot: 0u16,
                                offset: 4u16,
                                value: ::ridl_rt::flatbuffers::Field::Bool(false),
                            }; 2usize];
                            let mut __n = 0usize;
                            __fields[__n] = ::ridl_rt::flatbuffers::TableField {
                                slot: 0u16,
                                offset: 4u16,
                                value: ::ridl_rt::flatbuffers::Field::Offset(
                                    builder.push_string(__e.0.get())?,
                                ),
                            };
                            __n += 1;
                            __fields[__n] = ::ridl_rt::flatbuffers::TableField {
                                slot: 1u16,
                                offset: 8u16,
                                value: {
                                    let __s = __e.1;
                                    ::ridl_rt::flatbuffers::Field::U8(
                                        __s.get() as ::core::primitive::u8,
                                    )
                                },
                            };
                            __n += 1;
                            builder.push_table(9usize, 4usize, 2u16, &__fields[..__n])
                        }?,
                    );
            }
            builder.push_offset_vector(&__offsets)?
        }),
    };
    __n += 1;
    builder.push_table(8usize, 4usize, 1u16, &__fields[..__n])
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_verify_Tally(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    match ::ridl_rt::flatbuffers::field(buf, table, 0u16, 4usize)
        .map_err(::ridl_rt::payload::VerifyError::Structure)?
    {
        ::core::option::Option::Some(__p) => {
            let __v = ::ridl_rt::flatbuffers::vector(buf, __p, 4usize)
                .map_err(::ridl_rt::payload::VerifyError::Structure)?;
            if __v.len > 3usize {
                return ::core::result::Result::Err(
                    ::ridl_rt::payload::VerifyError::Contract(::ridl_rt::payload::Violation {
                        type_name: ::core::option::Option::Some("Tally"),
                        rule: ::ridl_rt::payload::Rule::Length,
                    }),
                );
            }
            for __i in 0..__v.len {
                let table = ::ridl_rt::flatbuffers::follow(buf, __v.element(__i, 4usize))
                    .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                match ::ridl_rt::flatbuffers::field(buf, table, 0u16, 4usize)
                    .map_err(::ridl_rt::payload::VerifyError::Structure)?
                {
                    ::core::option::Option::Some(__p) => {
                        let __s = ::ridl_rt::flatbuffers::string(buf, __p)
                            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                        Tag::check(__s)
                            .map_err(::ridl_rt::payload::VerifyError::Contract)?;
                    }
                    ::core::option::Option::None => {
                        return ::core::result::Result::Err(
                            ::ridl_rt::payload::VerifyError::Structure(
                                ::ridl_rt::payload::Malformed::MissingRequired,
                            ),
                        );
                    }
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
                let __key = ::ridl_rt::flatbuffers::string(
                        buf,
                        ::ridl_rt::flatbuffers::field(buf, table, 0u16, 4usize)
                            .map_err(::ridl_rt::payload::VerifyError::Structure)?
                            .unwrap_or(0usize),
                    )
                    .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                for __previous in 0..__i {
                    let __previous_key = {
                        let table = ::ridl_rt::flatbuffers::follow(
                                buf,
                                __v.element(__previous, 4usize),
                            )
                            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                        ::ridl_rt::flatbuffers::string(
                                buf,
                                ::ridl_rt::flatbuffers::field(buf, table, 0u16, 4usize)
                                    .map_err(::ridl_rt::payload::VerifyError::Structure)?
                                    .unwrap_or(0usize),
                            )
                            .map_err(::ridl_rt::payload::VerifyError::Structure)?
                    };
                    if __previous_key == __key {
                        return ::core::result::Result::Err(
                            ::ridl_rt::payload::VerifyError::Contract(::ridl_rt::payload::Violation {
                                type_name: ::core::option::Option::Some("Tally"),
                                rule: ::ridl_rt::payload::Rule::Unique,
                            }),
                        );
                    }
                }
            }
        }
        ::core::option::Option::None => {
            return ::core::result::Result::Err(
                ::ridl_rt::payload::VerifyError::Structure(
                    ::ridl_rt::payload::Malformed::MissingRequired,
                ),
            );
        }
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_decode_Tally(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> Tally {
    Tally {
        entries: {
            let __p = ::ridl_rt::flatbuffers::field(buf, table, 0u16, 4usize)
                .unwrap_or(::core::option::Option::None)
                .unwrap_or(0usize);
            {
                let __v = ::ridl_rt::flatbuffers::vector(buf, __p, 4usize)
                    .unwrap_or(::ridl_rt::flatbuffers::Vector {
                        len: 0,
                        first: 0,
                    });
                let mut __out = ::std::vec::Vec::with_capacity(__v.len);
                for __i in 0..__v.len {
                    let __t = ::ridl_rt::flatbuffers::follow(
                            buf,
                            __v.element(__i, 4usize),
                        )
                        .unwrap_or(0usize);
                    __out
                        .push((
                            {
                                let __p = ::ridl_rt::flatbuffers::field(
                                        buf,
                                        __t,
                                        0u16,
                                        4usize,
                                    )
                                    .unwrap_or(::core::option::Option::None)
                                    .unwrap_or(0usize);
                                Tag::new_unchecked(
                                    ::std::string::String::from(
                                        ::ridl_rt::flatbuffers::string(buf, __p).unwrap_or(""),
                                    ),
                                )
                            },
                            match ::ridl_rt::flatbuffers::field(buf, __t, 1u16, 1usize) {
                                ::core::result::Result::Ok(
                                    ::core::option::Option::Some(__p),
                                ) => {
                                    Level::new_unchecked(
                                        ::core::primitive::i64::from(
                                            ::ridl_rt::flatbuffers::read_u8(buf, __p).unwrap_or(0u8),
                                        ),
                                    )
                                }
                                _ => Level::new_unchecked(0i64),
                            },
                        ));
                }
                __out
            }
        },
    }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for Tally {
    /// The largest FlatBuffers buffer any legal `Tally` encodes to: 432 bytes.
    const MAX_SIZE: ::core::primitive::usize = 432usize;
    type Buffer = [::core::primitive::u8; 432usize];
    const BUFFER: Self::Buffer = [0u8; 432usize];
    type View<'a> = TallyFbView<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, TallyFbView<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let mut builder = ::ridl_rt::flatbuffers::Builder::new(out);
        let __root = __ridl_fb_encode_Tally(self, &mut builder)?;
        let bytes = builder.finish(__root, 8usize)?;
        let table = ::ridl_rt::flatbuffers::root(bytes).unwrap_or(0usize);
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: TallyFbView { buf: bytes, table },
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<TallyFbView<'_>, ::ridl_rt::payload::VerifyError> {
        let table = ::ridl_rt::flatbuffers::root(buf)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        __ridl_fb_verify_Tally(buf, table)?;
        ::core::result::Result::Ok(TallyFbView { buf, table })
    }
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::FlatBuffers>,
    ) -> Self {
        let __view = r.view();
        __ridl_fb_decode_Tally(__view.buf, __view.table)
    }
}
/// A `InlinePayload` value in FlatBuffers bytes, read in place without copying it.
///
/// A scalar, a string, a byte sequence and a nested table are
/// read in place and allocate nothing. A union and a collection
/// are decoded on access instead: a union's arms and a
/// collection's elements have no one view type to hand back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(deprecated)]
pub struct InlinePayloadFbView<'a> {
    pub(crate) buf: &'a [::core::primitive::u8],
    pub(crate) table: ::core::primitive::usize,
}
#[allow(deprecated)]
impl<'a> ::ridl_rt::payload::View<'a> for InlinePayloadFbView<'a> {
    fn bytes(&self) -> &'a [::core::primitive::u8] {
        self.buf
    }
}
#[allow(deprecated)]
impl<'a> InlinePayloadFbView<'a> {
    /// Reads `InlinePayload`'s `text` field in place.
    pub fn text(&self) -> &'a ::core::primitive::str {
        let __p = ::ridl_rt::flatbuffers::field(self.buf, self.table, 0u16, 4usize)
            .unwrap_or(::core::option::Option::None)
            .unwrap_or(0usize);
        ::ridl_rt::flatbuffers::string(self.buf, __p).unwrap_or("")
    }
    /// Reads `InlinePayload`'s `data` field in place.
    pub fn data(&self) -> &'a [::core::primitive::u8] {
        let __p = ::ridl_rt::flatbuffers::field(self.buf, self.table, 1u16, 4usize)
            .unwrap_or(::core::option::Option::None)
            .unwrap_or(0usize);
        {
            let __v = ::ridl_rt::flatbuffers::vector(self.buf, __p, 1usize)
                .unwrap_or(::ridl_rt::flatbuffers::Vector {
                    len: 0,
                    first: 0,
                });
            self.buf.get(__v.first..__v.first + __v.len).unwrap_or(&[])
        }
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_encode_InlinePayload(
    value: &InlinePayload,
    builder: &mut ::ridl_rt::flatbuffers::Builder<'_>,
) -> ::core::result::Result<
    ::ridl_rt::flatbuffers::Pos,
    ::ridl_rt::payload::EncodeError,
> {
    let mut __fields = [::ridl_rt::flatbuffers::TableField {
        slot: 0u16,
        offset: 4u16,
        value: ::ridl_rt::flatbuffers::Field::Bool(false),
    }; 2usize];
    let mut __n = 0usize;
    __fields[__n] = ::ridl_rt::flatbuffers::TableField {
        slot: 0u16,
        offset: 4u16,
        value: ::ridl_rt::flatbuffers::Field::Offset({
            let __s = value.text.as_str();
            if __s.chars().count() != 8usize {
                return ::core::result::Result::Err(
                    ::ridl_rt::payload::EncodeError::Contract(::ridl_rt::payload::Violation {
                        type_name: ::core::option::Option::Some("InlinePayload"),
                        rule: ::ridl_rt::payload::Rule::Length,
                    }),
                );
            }
            builder.push_string(__s)?
        }),
    };
    __n += 1;
    __fields[__n] = ::ridl_rt::flatbuffers::TableField {
        slot: 1u16,
        offset: 8u16,
        value: ::ridl_rt::flatbuffers::Field::Offset({
            let __s = value.data.as_slice();
            if __s.len() < 2usize || __s.len() > 4usize {
                return ::core::result::Result::Err(
                    ::ridl_rt::payload::EncodeError::Contract(::ridl_rt::payload::Violation {
                        type_name: ::core::option::Option::Some("InlinePayload"),
                        rule: ::ridl_rt::payload::Rule::Length,
                    }),
                );
            }
            builder.push_vector(__s, 1usize)?
        }),
    };
    __n += 1;
    builder.push_table(12usize, 4usize, 2u16, &__fields[..__n])
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_verify_InlinePayload(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    match ::ridl_rt::flatbuffers::field(buf, table, 0u16, 4usize)
        .map_err(::ridl_rt::payload::VerifyError::Structure)?
    {
        ::core::option::Option::Some(__p) => {
            let __s = ::ridl_rt::flatbuffers::string(buf, __p)
                .map_err(::ridl_rt::payload::VerifyError::Structure)?;
            (|| -> ::core::result::Result<(), ::ridl_rt::payload::Violation> {
                let __value = __s;
                if (__value.chars().count() as ::core::primitive::u64) < 8 {
                    return ::core::result::Result::Err(::ridl_rt::payload::Violation {
                        type_name: ::core::option::Option::Some("InlinePayload"),
                        rule: ::ridl_rt::payload::Rule::Length,
                    });
                }
                if (__value.chars().count() as ::core::primitive::u64) > 8 {
                    return ::core::result::Result::Err(::ridl_rt::payload::Violation {
                        type_name: ::core::option::Option::Some("InlinePayload"),
                        rule: ::ridl_rt::payload::Rule::Length,
                    });
                }
                ::core::result::Result::Ok(())
            })()
                .map_err(::ridl_rt::payload::VerifyError::Contract)?;
        }
        ::core::option::Option::None => {
            return ::core::result::Result::Err(
                ::ridl_rt::payload::VerifyError::Structure(
                    ::ridl_rt::payload::Malformed::MissingRequired,
                ),
            );
        }
    }
    match ::ridl_rt::flatbuffers::field(buf, table, 1u16, 4usize)
        .map_err(::ridl_rt::payload::VerifyError::Structure)?
    {
        ::core::option::Option::Some(__p) => {
            let __v = ::ridl_rt::flatbuffers::vector(buf, __p, 1usize)
                .map_err(::ridl_rt::payload::VerifyError::Structure)?;
            (|| -> ::core::result::Result<(), ::ridl_rt::payload::Violation> {
                let __value = &buf[__v.first..__v.first + __v.len];
                if (__value.len() as ::core::primitive::u64) < 2 {
                    return ::core::result::Result::Err(::ridl_rt::payload::Violation {
                        type_name: ::core::option::Option::Some("InlinePayload"),
                        rule: ::ridl_rt::payload::Rule::Length,
                    });
                }
                if (__value.len() as ::core::primitive::u64) > 4 {
                    return ::core::result::Result::Err(::ridl_rt::payload::Violation {
                        type_name: ::core::option::Option::Some("InlinePayload"),
                        rule: ::ridl_rt::payload::Rule::Length,
                    });
                }
                ::core::result::Result::Ok(())
            })()
                .map_err(::ridl_rt::payload::VerifyError::Contract)?;
        }
        ::core::option::Option::None => {
            return ::core::result::Result::Err(
                ::ridl_rt::payload::VerifyError::Structure(
                    ::ridl_rt::payload::Malformed::MissingRequired,
                ),
            );
        }
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_decode_InlinePayload(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> InlinePayload {
    InlinePayload {
        text: {
            let __p = ::ridl_rt::flatbuffers::field(buf, table, 0u16, 4usize)
                .unwrap_or(::core::option::Option::None)
                .unwrap_or(0usize);
            ::std::string::String::from(
                ::ridl_rt::flatbuffers::string(buf, __p).unwrap_or(""),
            )
        },
        data: {
            let __p = ::ridl_rt::flatbuffers::field(buf, table, 1u16, 4usize)
                .unwrap_or(::core::option::Option::None)
                .unwrap_or(0usize);
            {
                let __v = ::ridl_rt::flatbuffers::vector(buf, __p, 1usize)
                    .unwrap_or(::ridl_rt::flatbuffers::Vector {
                        len: 0,
                        first: 0,
                    });
                buf.get(__v.first..__v.first + __v.len).unwrap_or(&[]).to_vec()
            }
        },
    }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for InlinePayload {
    /// The largest FlatBuffers buffer any legal `InlinePayload` encodes to: 118 bytes.
    const MAX_SIZE: ::core::primitive::usize = 118usize;
    type Buffer = [::core::primitive::u8; 118usize];
    const BUFFER: Self::Buffer = [0u8; 118usize];
    type View<'a> = InlinePayloadFbView<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, InlinePayloadFbView<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let mut builder = ::ridl_rt::flatbuffers::Builder::new(out);
        let __root = __ridl_fb_encode_InlinePayload(self, &mut builder)?;
        let bytes = builder.finish(__root, 8usize)?;
        let table = ::ridl_rt::flatbuffers::root(bytes).unwrap_or(0usize);
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: InlinePayloadFbView {
                buf: bytes,
                table,
            },
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<
        InlinePayloadFbView<'_>,
        ::ridl_rt::payload::VerifyError,
    > {
        let table = ::ridl_rt::flatbuffers::root(buf)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        __ridl_fb_verify_InlinePayload(buf, table)?;
        ::core::result::Result::Ok(InlinePayloadFbView { buf, table })
    }
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::FlatBuffers>,
    ) -> Self {
        let __view = r.view();
        __ridl_fb_decode_InlinePayload(__view.buf, __view.table)
    }
}
/// A `ValveSetBothParams` value in FlatBuffers bytes, read in place without copying it.
///
/// A scalar, a string, a byte sequence and a nested table are
/// read in place and allocate nothing. A union and a collection
/// are decoded on access instead: a union's arms and a
/// collection's elements have no one view type to hand back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(deprecated)]
pub struct ValveSetBothParamsFbView<'a> {
    pub(crate) buf: &'a [::core::primitive::u8],
    pub(crate) table: ::core::primitive::usize,
}
#[allow(deprecated)]
impl<'a> ::ridl_rt::payload::View<'a> for ValveSetBothParamsFbView<'a> {
    fn bytes(&self) -> &'a [::core::primitive::u8] {
        self.buf
    }
}
#[allow(deprecated)]
impl<'a> ValveSetBothParamsFbView<'a> {
    /// Reads `ValveSetBothParams`'s `level` field in place.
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
    /// Reads `ValveSetBothParams`'s `window` field in place.
    pub fn window(&self) -> Window {
        match ::ridl_rt::flatbuffers::field(self.buf, self.table, 1u16, 4usize) {
            ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
                Window::new_unchecked(
                    ::core::primitive::i64::from(
                        ::ridl_rt::flatbuffers::read_u32(self.buf, __p).unwrap_or(0u32),
                    ),
                )
            }
            _ => Window::new_unchecked(0i64),
        }
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_encode_ValveSetBothParams(
    value: &ValveSetBothParams,
    builder: &mut ::ridl_rt::flatbuffers::Builder<'_>,
) -> ::core::result::Result<
    ::ridl_rt::flatbuffers::Pos,
    ::ridl_rt::payload::EncodeError,
> {
    let mut __fields = [::ridl_rt::flatbuffers::TableField {
        slot: 0u16,
        offset: 4u16,
        value: ::ridl_rt::flatbuffers::Field::Bool(false),
    }; 2usize];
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
    __fields[__n] = ::ridl_rt::flatbuffers::TableField {
        slot: 1u16,
        offset: 8u16,
        value: {
            let __s = value.window;
            ::ridl_rt::flatbuffers::Field::U32(__s.get() as ::core::primitive::u32)
        },
    };
    __n += 1;
    builder.push_table(12usize, 4usize, 2u16, &__fields[..__n])
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_verify_ValveSetBothParams(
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
            4usize,
        )
        .map_err(::ridl_rt::payload::VerifyError::Structure)?
    {
        let __raw = ::ridl_rt::flatbuffers::read_u32(buf, __p)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        Window::check(&(::core::primitive::i64::from(__raw)))
            .map_err(::ridl_rt::payload::VerifyError::Contract)?;
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_decode_ValveSetBothParams(
    buf: &[::core::primitive::u8],
    table: ::core::primitive::usize,
) -> ValveSetBothParams {
    ValveSetBothParams {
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
        window: match ::ridl_rt::flatbuffers::field(buf, table, 1u16, 4usize) {
            ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
                Window::new_unchecked(
                    ::core::primitive::i64::from(
                        ::ridl_rt::flatbuffers::read_u32(buf, __p).unwrap_or(0u32),
                    ),
                )
            }
            _ => Window::new_unchecked(0i64),
        },
    }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers>
for ValveSetBothParams {
    /// The largest FlatBuffers buffer any legal `ValveSetBothParams` encodes to: 56 bytes.
    const MAX_SIZE: ::core::primitive::usize = 56usize;
    type Buffer = [::core::primitive::u8; 56usize];
    const BUFFER: Self::Buffer = [0u8; 56usize];
    type View<'a> = ValveSetBothParamsFbView<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, ValveSetBothParamsFbView<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let mut builder = ::ridl_rt::flatbuffers::Builder::new(out);
        let __root = __ridl_fb_encode_ValveSetBothParams(self, &mut builder)?;
        let bytes = builder.finish(__root, 8usize)?;
        let table = ::ridl_rt::flatbuffers::root(bytes).unwrap_or(0usize);
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: ValveSetBothParamsFbView {
                buf: bytes,
                table,
            },
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<
        ValveSetBothParamsFbView<'_>,
        ::ridl_rt::payload::VerifyError,
    > {
        let table = ::ridl_rt::flatbuffers::root(buf)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        __ridl_fb_verify_ValveSetBothParams(buf, table)?;
        ::core::result::Result::Ok(ValveSetBothParamsFbView {
            buf,
            table,
        })
    }
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::FlatBuffers>,
    ) -> Self {
        let __view = r.view();
        __ridl_fb_decode_ValveSetBothParams(__view.buf, __view.table)
    }
}
/// A `ValveStatusParams` value in FlatBuffers bytes, read in place without copying it.
///
/// A scalar, a string, a byte sequence and a nested table are
/// read in place and allocate nothing. A union and a collection
/// are decoded on access instead: a union's arms and a
/// collection's elements have no one view type to hand back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(deprecated)]
pub struct ValveStatusParamsFbView<'a> {
    pub(crate) buf: &'a [::core::primitive::u8],
    pub(crate) table: ::core::primitive::usize,
}
#[allow(deprecated)]
impl<'a> ::ridl_rt::payload::View<'a> for ValveStatusParamsFbView<'a> {
    fn bytes(&self) -> &'a [::core::primitive::u8] {
        self.buf
    }
}
#[allow(deprecated)]
impl<'a> ValveStatusParamsFbView<'a> {}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_encode_ValveStatusParams(
    _value: &ValveStatusParams,
    builder: &mut ::ridl_rt::flatbuffers::Builder<'_>,
) -> ::core::result::Result<
    ::ridl_rt::flatbuffers::Pos,
    ::ridl_rt::payload::EncodeError,
> {
    builder.push_table(4usize, 4usize, 0u16, &[])
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_verify_ValveStatusParams(
    _buf: &[::core::primitive::u8],
    _table: ::core::primitive::usize,
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_fb_decode_ValveStatusParams(
    _buf: &[::core::primitive::u8],
    _table: ::core::primitive::usize,
) -> ValveStatusParams {
    ValveStatusParams {}
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers>
for ValveStatusParams {
    /// The largest FlatBuffers buffer any legal `ValveStatusParams` encodes to: 33 bytes.
    const MAX_SIZE: ::core::primitive::usize = 33usize;
    type Buffer = [::core::primitive::u8; 33usize];
    const BUFFER: Self::Buffer = [0u8; 33usize];
    type View<'a> = ValveStatusParamsFbView<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, ValveStatusParamsFbView<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let mut builder = ::ridl_rt::flatbuffers::Builder::new(out);
        let __root = __ridl_fb_encode_ValveStatusParams(self, &mut builder)?;
        let bytes = builder.finish(__root, 8usize)?;
        let table = ::ridl_rt::flatbuffers::root(bytes).unwrap_or(0usize);
        ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
            bytes,
            view: ValveStatusParamsFbView {
                buf: bytes,
                table,
            },
        })
    }
    fn verify(
        buf: &[::core::primitive::u8],
    ) -> ::core::result::Result<
        ValveStatusParamsFbView<'_>,
        ::ridl_rt::payload::VerifyError,
    > {
        let table = ::ridl_rt::flatbuffers::root(buf)
            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
        __ridl_fb_verify_ValveStatusParams(buf, table)?;
        ::core::result::Result::Ok(ValveStatusParamsFbView {
            buf,
            table,
        })
    }
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::FlatBuffers>,
    ) -> Self {
        let __view = r.view();
        __ridl_fb_decode_ValveStatusParams(__view.buf, __view.table)
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_len_Temperature(
    value: &Temperature,
) -> ::core::primitive::usize {
    let mut __n = 0usize;
    {
        let __s = *value;
        let __r = ::core::primitive::u64::from(
            ::ridl_rt::proto3::zigzag32(__s.get() as ::core::primitive::i32),
        );
        if __r != 0 {
            __n = __n.saturating_add(1usize + ::ridl_rt::proto3::varint_len(__r));
        }
    }
    __n
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_encode_Temperature(
    value: &Temperature,
    writer: &mut ::ridl_rt::proto3::Writer<'_>,
) -> ::core::result::Result<(), ::ridl_rt::payload::EncodeError> {
    {
        let __s = *value;
        let __r = ::core::primitive::u64::from(
            ::ridl_rt::proto3::zigzag32(__s.get() as ::core::primitive::i32),
        );
        if __r != 0 {
            writer.tag(1u32, ::ridl_rt::proto3::WireType::Varint);
            writer.varint(__r);
        }
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_verify_Temperature(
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
                        ::ridl_rt::proto3::unzigzag32_checked(__raw)
                            .map_err(::ridl_rt::payload::VerifyError::Structure)?,
                    );
                    Temperature::check(&__v)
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
pub(crate) fn __ridl_pb_decode_Temperature(
    buf: &[::core::primitive::u8],
) -> Temperature {
    let mut __f0 = Temperature::new_unchecked(0i64);
    let mut __reader = ::ridl_rt::proto3::Reader::new(buf);
    while let ::core::option::Option::Some(::core::result::Result::Ok(__field)) = __reader
        .next()
    {
        if __field.number == 1u32 {
            if let ::ridl_rt::proto3::Value::Varint(__raw) = __field.value {
                __f0 = Temperature::new_unchecked(
                    ::core::primitive::i64::from(
                        ::ridl_rt::proto3::unzigzag32_checked(__raw).unwrap_or(0i32),
                    ),
                );
            }
        }
    }
    __f0
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for Temperature {
    /// The largest proto3 message any legal `Temperature` encodes to: 6 bytes.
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
        let __needed = __ridl_pb_len_Temperature(self);
        ::ridl_rt::proto3::check_capacity(__needed, out)?;
        let mut __writer = ::ridl_rt::proto3::Writer::new(out);
        __ridl_pb_encode_Temperature(self, &mut __writer)?;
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
        __ridl_pb_verify_Temperature(buf)?;
        ::core::result::Result::Ok(::ridl_rt::proto3::Verified::new(buf))
    }
    #[allow(clippy::collapsible_if)]
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::Proto3>,
    ) -> Self {
        __ridl_pb_decode_Temperature(::ridl_rt::payload::View::bytes(r.view()))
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
pub(crate) fn __ridl_pb_len_Window(value: &Window) -> ::core::primitive::usize {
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
pub(crate) fn __ridl_pb_encode_Window(
    value: &Window,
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
pub(crate) fn __ridl_pb_verify_Window(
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
                    Window::check(&__v)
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
pub(crate) fn __ridl_pb_decode_Window(buf: &[::core::primitive::u8]) -> Window {
    let mut __f0 = Window::new_unchecked(0i64);
    let mut __reader = ::ridl_rt::proto3::Reader::new(buf);
    while let ::core::option::Option::Some(::core::result::Result::Ok(__field)) = __reader
        .next()
    {
        if __field.number == 1u32 {
            if let ::ridl_rt::proto3::Value::Varint(__raw) = __field.value {
                __f0 = Window::new_unchecked(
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
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for Window {
    /// The largest proto3 message any legal `Window` encodes to: 6 bytes.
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
        let __needed = __ridl_pb_len_Window(self);
        ::ridl_rt::proto3::check_capacity(__needed, out)?;
        let mut __writer = ::ridl_rt::proto3::Writer::new(out);
        __ridl_pb_encode_Window(self, &mut __writer)?;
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
        __ridl_pb_verify_Window(buf)?;
        ::core::result::Result::Ok(::ridl_rt::proto3::Verified::new(buf))
    }
    #[allow(clippy::collapsible_if)]
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::Proto3>,
    ) -> Self {
        __ridl_pb_decode_Window(::ridl_rt::payload::View::bytes(r.view()))
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_len_Average(value: &Average) -> ::core::primitive::usize {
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
pub(crate) fn __ridl_pb_encode_Average(
    value: &Average,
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
pub(crate) fn __ridl_pb_verify_Average(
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
                    Average::check(&__v)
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
pub(crate) fn __ridl_pb_decode_Average(buf: &[::core::primitive::u8]) -> Average {
    let mut __f0 = Average::new_unchecked(0i64);
    let mut __reader = ::ridl_rt::proto3::Reader::new(buf);
    while let ::core::option::Option::Some(::core::result::Result::Ok(__field)) = __reader
        .next()
    {
        if __field.number == 1u32 {
            if let ::ridl_rt::proto3::Value::Varint(__raw) = __field.value {
                __f0 = Average::new_unchecked(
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
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for Average {
    /// The largest proto3 message any legal `Average` encodes to: 6 bytes.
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
        let __needed = __ridl_pb_len_Average(self);
        ::ridl_rt::proto3::check_capacity(__needed, out)?;
        let mut __writer = ::ridl_rt::proto3::Writer::new(out);
        __ridl_pb_encode_Average(self, &mut __writer)?;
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
        __ridl_pb_verify_Average(buf)?;
        ::core::result::Result::Ok(::ridl_rt::proto3::Verified::new(buf))
    }
    #[allow(clippy::collapsible_if)]
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::Proto3>,
    ) -> Self {
        __ridl_pb_decode_Average(::ridl_rt::payload::View::bytes(r.view()))
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_len_Health(value: &Health) -> ::core::primitive::usize {
    let mut __n = 0usize;
    {
        let __s = *value;
        let __r = ::core::primitive::i64::from(__s) as ::core::primitive::u64;
        if __r != 0 {
            __n = __n.saturating_add(1usize + ::ridl_rt::proto3::varint_len(__r));
        }
    }
    __n
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_encode_Health(
    value: &Health,
    writer: &mut ::ridl_rt::proto3::Writer<'_>,
) -> ::core::result::Result<(), ::ridl_rt::payload::EncodeError> {
    {
        let __s = *value;
        let __r = ::core::primitive::i64::from(__s) as ::core::primitive::u64;
        if __r != 0 {
            writer.tag(1u32, ::ridl_rt::proto3::WireType::Varint);
            writer.varint(__r);
        }
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_verify_Health(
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
                        ::ridl_rt::proto3::narrow_i32(__raw)
                            .map_err(::ridl_rt::payload::VerifyError::Structure)?,
                    );
                    <Health as ::core::convert::TryFrom<
                        ::core::primitive::i64,
                    >>::try_from(__v)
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
pub(crate) fn __ridl_pb_decode_Health(buf: &[::core::primitive::u8]) -> Health {
    let mut __f0 = Health::Ok;
    let mut __reader = ::ridl_rt::proto3::Reader::new(buf);
    while let ::core::option::Option::Some(::core::result::Result::Ok(__field)) = __reader
        .next()
    {
        if __field.number == 1u32 {
            if let ::ridl_rt::proto3::Value::Varint(__raw) = __field.value {
                __f0 = <Health as ::core::convert::TryFrom<
                    ::core::primitive::i64,
                >>::try_from(
                        ::core::primitive::i64::from(
                            ::ridl_rt::proto3::narrow_i32(__raw).unwrap_or(0i32),
                        ),
                    )
                    .unwrap_or(Health::Ok);
            }
        }
    }
    __f0
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for Health {
    /// The largest proto3 message any legal `Health` encodes to: 2 bytes.
    const MAX_SIZE: ::core::primitive::usize = 2usize;
    type Buffer = [::core::primitive::u8; 2usize];
    const BUFFER: Self::Buffer = [0u8; 2usize];
    type View<'a> = ::ridl_rt::proto3::Verified<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, ::ridl_rt::proto3::Verified<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let __needed = __ridl_pb_len_Health(self);
        ::ridl_rt::proto3::check_capacity(__needed, out)?;
        let mut __writer = ::ridl_rt::proto3::Writer::new(out);
        __ridl_pb_encode_Health(self, &mut __writer)?;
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
        __ridl_pb_verify_Health(buf)?;
        ::core::result::Result::Ok(::ridl_rt::proto3::Verified::new(buf))
    }
    #[allow(clippy::collapsible_if)]
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::Proto3>,
    ) -> Self {
        __ridl_pb_decode_Health(::ridl_rt::payload::View::bytes(r.view()))
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_len_Warning(value: &Warning) -> ::core::primitive::usize {
    let mut __n = 0usize;
    {
        let __s = value.code;
        let __r = __s.get() as ::core::primitive::u64;
        if __r != 0 {
            __n = __n.saturating_add(1usize + ::ridl_rt::proto3::varint_len(__r));
        }
    }
    {
        let __s = value.health;
        let __r = ::core::primitive::i64::from(__s) as ::core::primitive::u64;
        if __r != 0 {
            __n = __n.saturating_add(1usize + ::ridl_rt::proto3::varint_len(__r));
        }
    }
    __n
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_encode_Warning(
    value: &Warning,
    writer: &mut ::ridl_rt::proto3::Writer<'_>,
) -> ::core::result::Result<(), ::ridl_rt::payload::EncodeError> {
    {
        let __s = value.code;
        let __r = __s.get() as ::core::primitive::u64;
        if __r != 0 {
            writer.tag(1u32, ::ridl_rt::proto3::WireType::Varint);
            writer.varint(__r);
        }
    }
    {
        let __s = value.health;
        let __r = ::core::primitive::i64::from(__s) as ::core::primitive::u64;
        if __r != 0 {
            writer.tag(2u32, ::ridl_rt::proto3::WireType::Varint);
            writer.varint(__r);
        }
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_verify_Warning(
    buf: &[::core::primitive::u8],
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    let mut __seen = [false; 2usize];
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
                            ::ridl_rt::proto3::narrow_i32(__raw)
                                .map_err(::ridl_rt::payload::VerifyError::Structure)?,
                        );
                        <Health as ::core::convert::TryFrom<
                            ::core::primitive::i64,
                        >>::try_from(__v)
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
pub(crate) fn __ridl_pb_decode_Warning(buf: &[::core::primitive::u8]) -> Warning {
    let mut __f0 = Level::new_unchecked(0i64);
    let mut __f1 = Health::Ok;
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
                    __f1 = <Health as ::core::convert::TryFrom<
                        ::core::primitive::i64,
                    >>::try_from(
                            ::core::primitive::i64::from(
                                ::ridl_rt::proto3::narrow_i32(__raw).unwrap_or(0i32),
                            ),
                        )
                        .unwrap_or(Health::Ok);
                }
            }
            _ => {}
        }
    }
    Warning {
        code: __f0,
        health: __f1,
    }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for Warning {
    /// The largest proto3 message any legal `Warning` encodes to: 8 bytes.
    const MAX_SIZE: ::core::primitive::usize = 8usize;
    type Buffer = [::core::primitive::u8; 8usize];
    const BUFFER: Self::Buffer = [0u8; 8usize];
    type View<'a> = ::ridl_rt::proto3::Verified<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, ::ridl_rt::proto3::Verified<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let __needed = __ridl_pb_len_Warning(self);
        ::ridl_rt::proto3::check_capacity(__needed, out)?;
        let mut __writer = ::ridl_rt::proto3::Writer::new(out);
        __ridl_pb_encode_Warning(self, &mut __writer)?;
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
        __ridl_pb_verify_Warning(buf)?;
        ::core::result::Result::Ok(::ridl_rt::proto3::Verified::new(buf))
    }
    #[allow(clippy::collapsible_if)]
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::Proto3>,
    ) -> Self {
        __ridl_pb_decode_Warning(::ridl_rt::payload::View::bytes(r.view()))
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_len_Tag(value: &Tag) -> ::core::primitive::usize {
    let mut __n = 0usize;
    {
        let __s = value.get();
        __n = __n
            .saturating_add(1usize)
            .saturating_add(
                ::ridl_rt::proto3::varint_len(__s.len() as ::core::primitive::u64),
            )
            .saturating_add(__s.len());
    }
    __n
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_encode_Tag(
    value: &Tag,
    writer: &mut ::ridl_rt::proto3::Writer<'_>,
) -> ::core::result::Result<(), ::ridl_rt::payload::EncodeError> {
    {
        let __s = value.get();
        writer.tag(1u32, ::ridl_rt::proto3::WireType::Len);
        writer.varint(__s.len() as ::core::primitive::u64);
        writer.bytes(__s.as_bytes());
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_verify_Tag(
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
                ::ridl_rt::proto3::Value::Len(__b) => {
                    let __s = ::ridl_rt::proto3::utf8(__b)
                        .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                    Tag::check(__s).map_err(::ridl_rt::payload::VerifyError::Contract)?;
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
    if !__seen[0usize] {
        return ::core::result::Result::Err(
            ::ridl_rt::payload::VerifyError::Structure(
                ::ridl_rt::payload::Malformed::MissingRequired,
            ),
        );
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_decode_Tag(buf: &[::core::primitive::u8]) -> Tag {
    let mut __f0 = Tag::new_unchecked(::std::string::String::new());
    let mut __reader = ::ridl_rt::proto3::Reader::new(buf);
    while let ::core::option::Option::Some(::core::result::Result::Ok(__field)) = __reader
        .next()
    {
        if __field.number == 1u32 {
            if let ::ridl_rt::proto3::Value::Len(__b) = __field.value {
                __f0 = Tag::new_unchecked(
                    ::std::string::String::from(
                        ::ridl_rt::proto3::utf8(__b).unwrap_or(""),
                    ),
                );
            }
        }
    }
    __f0
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for Tag {
    /// The largest proto3 message any legal `Tag` encodes to: 66 bytes.
    const MAX_SIZE: ::core::primitive::usize = 66usize;
    type Buffer = [::core::primitive::u8; 66usize];
    const BUFFER: Self::Buffer = [0u8; 66usize];
    type View<'a> = ::ridl_rt::proto3::Verified<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, ::ridl_rt::proto3::Verified<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let __needed = __ridl_pb_len_Tag(self);
        ::ridl_rt::proto3::check_capacity(__needed, out)?;
        let mut __writer = ::ridl_rt::proto3::Writer::new(out);
        __ridl_pb_encode_Tag(self, &mut __writer)?;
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
        __ridl_pb_verify_Tag(buf)?;
        ::core::result::Result::Ok(::ridl_rt::proto3::Verified::new(buf))
    }
    #[allow(clippy::collapsible_if)]
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::Proto3>,
    ) -> Self {
        __ridl_pb_decode_Tag(::ridl_rt::payload::View::bytes(r.view()))
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_len_Log(value: &Log) -> ::core::primitive::usize {
    let mut __n = 0usize;
    {
        let __c = &value.samples;
        if !__c.is_empty() {
            let mut __l = 0usize;
            for __e in __c.iter() {
                let __s = *__e;
                let __r = __s.get() as ::core::primitive::u64;
                __l = __l.saturating_add(::ridl_rt::proto3::varint_len(__r));
            }
            __n = __n
                .saturating_add(1usize)
                .saturating_add(
                    ::ridl_rt::proto3::varint_len(__l as ::core::primitive::u64),
                )
                .saturating_add(__l);
        }
    }
    if let ::core::option::Option::Some(__v) = &value.note {
        {
            let __s = __v.get();
            __n = __n
                .saturating_add(1usize)
                .saturating_add(
                    ::ridl_rt::proto3::varint_len(__s.len() as ::core::primitive::u64),
                )
                .saturating_add(__s.len());
        }
    }
    __n
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_encode_Log(
    value: &Log,
    writer: &mut ::ridl_rt::proto3::Writer<'_>,
) -> ::core::result::Result<(), ::ridl_rt::payload::EncodeError> {
    {
        let __c = &value.samples;
        if __c.len() < 2usize || __c.len() > 8usize {
            return ::core::result::Result::Err(
                ::ridl_rt::payload::EncodeError::Contract(::ridl_rt::payload::Violation {
                    type_name: ::core::option::Option::Some("Log"),
                    rule: ::ridl_rt::payload::Rule::Length,
                }),
            );
        }
        if !__c.is_empty() {
            let mut __l = 0usize;
            for __e in __c.iter() {
                let __s = *__e;
                let __r = __s.get() as ::core::primitive::u64;
                __l = __l.saturating_add(::ridl_rt::proto3::varint_len(__r));
            }
            writer.tag(1u32, ::ridl_rt::proto3::WireType::Len);
            writer.varint(__l as ::core::primitive::u64);
            for __e in __c.iter() {
                let __s = *__e;
                let __r = __s.get() as ::core::primitive::u64;
                writer.varint(__r);
            }
        }
    }
    if let ::core::option::Option::Some(__v) = &value.note {
        {
            let __s = __v.get();
            writer.tag(2u32, ::ridl_rt::proto3::WireType::Len);
            writer.varint(__s.len() as ::core::primitive::u64);
            writer.bytes(__s.as_bytes());
        }
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_verify_Log(
    buf: &[::core::primitive::u8],
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    let mut __seen = [false; 2usize];
    let mut __c0 = 0usize;
    let mut __reader = ::ridl_rt::proto3::Reader::new(buf);
    while let ::core::option::Option::Some(__field) = __reader.next() {
        let __field = __field.map_err(::ridl_rt::payload::VerifyError::Structure)?;
        match __field.number {
            1u32 => {
                __seen[0usize] = true;
                match __field.value {
                    ::ridl_rt::proto3::Value::Len(__run) => {
                        let mut __at = 0usize;
                        while __at < __run.len() {
                            let __raw = ::ridl_rt::proto3::read_varint(__run, &mut __at)
                                .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                            let __v = ::core::primitive::i64::from(
                                ::ridl_rt::proto3::narrow_u32(__raw)
                                    .map_err(::ridl_rt::payload::VerifyError::Structure)?,
                            );
                            Window::check(&__v)
                                .map_err(::ridl_rt::payload::VerifyError::Contract)?;
                            __c0 += 1usize;
                        }
                    }
                    ::ridl_rt::proto3::Value::Varint(__raw) => {
                        let __v = ::core::primitive::i64::from(
                            ::ridl_rt::proto3::narrow_u32(__raw)
                                .map_err(::ridl_rt::payload::VerifyError::Structure)?,
                        );
                        Window::check(&__v)
                            .map_err(::ridl_rt::payload::VerifyError::Contract)?;
                        __c0 += 1usize;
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
                    ::ridl_rt::proto3::Value::Len(__b) => {
                        let __s = ::ridl_rt::proto3::utf8(__b)
                            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                        Tag::check(__s)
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
    if !__seen[0usize] {
        return ::core::result::Result::Err(
            ::ridl_rt::payload::VerifyError::Structure(
                ::ridl_rt::payload::Malformed::MissingRequired,
            ),
        );
    }
    if !(2usize..=8usize).contains(&__c0) {
        return ::core::result::Result::Err(
            ::ridl_rt::payload::VerifyError::Contract(::ridl_rt::payload::Violation {
                type_name: ::core::option::Option::Some("Log"),
                rule: ::ridl_rt::payload::Rule::Length,
            }),
        );
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_decode_Log(buf: &[::core::primitive::u8]) -> Log {
    let mut __f0 = ::std::vec::Vec::new();
    let mut __f1 = ::core::option::Option::None;
    let mut __reader = ::ridl_rt::proto3::Reader::new(buf);
    while let ::core::option::Option::Some(::core::result::Result::Ok(__field)) = __reader
        .next()
    {
        match __field.number {
            1u32 => {
                match __field.value {
                    ::ridl_rt::proto3::Value::Len(__run) => {
                        let mut __at = 0usize;
                        while __at < __run.len() {
                            match ::ridl_rt::proto3::read_varint(__run, &mut __at) {
                                ::core::result::Result::Ok(__raw) => {
                                    __f0.push(
                                        Window::new_unchecked(
                                            ::core::primitive::i64::from(
                                                ::ridl_rt::proto3::narrow_u32(__raw).unwrap_or(0u32),
                                            ),
                                        ),
                                    );
                                }
                                ::core::result::Result::Err(_) => break,
                            }
                        }
                    }
                    ::ridl_rt::proto3::Value::Varint(__raw) => {
                        __f0.push(
                            Window::new_unchecked(
                                ::core::primitive::i64::from(
                                    ::ridl_rt::proto3::narrow_u32(__raw).unwrap_or(0u32),
                                ),
                            ),
                        );
                    }
                    _ => {}
                }
            }
            2u32 => {
                if let ::ridl_rt::proto3::Value::Len(__b) = __field.value {
                    __f1 = ::core::option::Option::Some(
                        Tag::new_unchecked(
                            ::std::string::String::from(
                                ::ridl_rt::proto3::utf8(__b).unwrap_or(""),
                            ),
                        ),
                    );
                }
            }
            _ => {}
        }
    }
    Log { samples: __f0, note: __f1 }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for Log {
    /// The largest proto3 message any legal `Log` encodes to: 108 bytes.
    const MAX_SIZE: ::core::primitive::usize = 108usize;
    type Buffer = [::core::primitive::u8; 108usize];
    const BUFFER: Self::Buffer = [0u8; 108usize];
    type View<'a> = ::ridl_rt::proto3::Verified<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, ::ridl_rt::proto3::Verified<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let __needed = __ridl_pb_len_Log(self);
        ::ridl_rt::proto3::check_capacity(__needed, out)?;
        let mut __writer = ::ridl_rt::proto3::Writer::new(out);
        __ridl_pb_encode_Log(self, &mut __writer)?;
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
        __ridl_pb_verify_Log(buf)?;
        ::core::result::Result::Ok(::ridl_rt::proto3::Verified::new(buf))
    }
    #[allow(clippy::collapsible_if)]
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::Proto3>,
    ) -> Self {
        __ridl_pb_decode_Log(::ridl_rt::payload::View::bytes(r.view()))
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_len_Tally(value: &Tally) -> ::core::primitive::usize {
    let mut __n = 0usize;
    {
        let __c = &value.entries;
        for __e in __c.iter() {
            let __l = {
                let mut __n = 0usize;
                {
                    let __s = __e.0.get();
                    if !__s.is_empty() {
                        __n = __n
                            .saturating_add(1usize)
                            .saturating_add(
                                ::ridl_rt::proto3::varint_len(
                                    __s.len() as ::core::primitive::u64,
                                ),
                            )
                            .saturating_add(__s.len());
                    }
                }
                {
                    let __s = __e.1;
                    let __r = __s.get() as ::core::primitive::u64;
                    if __r != 0 {
                        __n = __n
                            .saturating_add(1usize + ::ridl_rt::proto3::varint_len(__r));
                    }
                }
                __n
            };
            __n = __n
                .saturating_add(1usize)
                .saturating_add(
                    ::ridl_rt::proto3::varint_len(__l as ::core::primitive::u64),
                )
                .saturating_add(__l);
        }
    }
    __n
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_encode_Tally(
    value: &Tally,
    writer: &mut ::ridl_rt::proto3::Writer<'_>,
) -> ::core::result::Result<(), ::ridl_rt::payload::EncodeError> {
    {
        let __c = &value.entries;
        if __c.len() > 3usize {
            return ::core::result::Result::Err(
                ::ridl_rt::payload::EncodeError::Contract(::ridl_rt::payload::Violation {
                    type_name: ::core::option::Option::Some("Tally"),
                    rule: ::ridl_rt::payload::Rule::Length,
                }),
            );
        }
        for (__i, __e) in __c.iter().enumerate() {
            for __p in __c[..__i].iter() {
                if __p.0 == __e.0 {
                    return ::core::result::Result::Err(
                        ::ridl_rt::payload::EncodeError::Contract(::ridl_rt::payload::Violation {
                            type_name: ::core::option::Option::Some("Tally"),
                            rule: ::ridl_rt::payload::Rule::Unique,
                        }),
                    );
                }
            }
        }
        for __e in __c.iter() {
            let __l = {
                let mut __n = 0usize;
                {
                    let __s = __e.0.get();
                    if !__s.is_empty() {
                        __n = __n
                            .saturating_add(1usize)
                            .saturating_add(
                                ::ridl_rt::proto3::varint_len(
                                    __s.len() as ::core::primitive::u64,
                                ),
                            )
                            .saturating_add(__s.len());
                    }
                }
                {
                    let __s = __e.1;
                    let __r = __s.get() as ::core::primitive::u64;
                    if __r != 0 {
                        __n = __n
                            .saturating_add(1usize + ::ridl_rt::proto3::varint_len(__r));
                    }
                }
                __n
            };
            writer.tag(1u32, ::ridl_rt::proto3::WireType::Len);
            writer.varint(__l as ::core::primitive::u64);
            {
                let __s = __e.0.get();
                if !__s.is_empty() {
                    writer.tag(1u32, ::ridl_rt::proto3::WireType::Len);
                    writer.varint(__s.len() as ::core::primitive::u64);
                    writer.bytes(__s.as_bytes());
                }
            }
            {
                let __s = __e.1;
                let __r = __s.get() as ::core::primitive::u64;
                if __r != 0 {
                    writer.tag(2u32, ::ridl_rt::proto3::WireType::Varint);
                    writer.varint(__r);
                }
            }
        }
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_verify_Tally(
    buf: &[::core::primitive::u8],
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    let mut __seen = [false; 1usize];
    let mut __c0 = 0usize;
    let mut __reader = ::ridl_rt::proto3::Reader::new(buf);
    while let ::core::option::Option::Some(__field) = __reader.next() {
        let __field = __field.map_err(::ridl_rt::payload::VerifyError::Structure)?;
        if __field.number == 1u32 {
            __seen[0usize] = true;
            match __field.value {
                ::ridl_rt::proto3::Value::Len(__b) => {
                    {
                        let mut __seen = [false; 2usize];
                        let mut __reader = ::ridl_rt::proto3::Reader::new(__b);
                        while let ::core::option::Option::Some(__field) = __reader.next()
                        {
                            let __field = __field
                                .map_err(::ridl_rt::payload::VerifyError::Structure)?;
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
                                        ::ridl_rt::proto3::Value::Len(__b) => {
                                            let __s = ::ridl_rt::proto3::utf8(__b)
                                                .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                                            Tag::check(__s)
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
                                _ => {}
                            }
                        }
                        if !__seen[0usize] {
                            return ::core::result::Result::Err(
                                ::ridl_rt::payload::VerifyError::Structure(
                                    ::ridl_rt::payload::Malformed::MissingRequired,
                                ),
                            );
                        }
                    }
                    if __c0 >= 3usize {
                        return ::core::result::Result::Err(
                            ::ridl_rt::payload::VerifyError::Contract(::ridl_rt::payload::Violation {
                                type_name: ::core::option::Option::Some("Tally"),
                                rule: ::ridl_rt::payload::Rule::Length,
                            }),
                        );
                    }
                    let __k = {
                        let mut __k = &[] as &[::core::primitive::u8];
                        let mut __reader = ::ridl_rt::proto3::Reader::new(__b);
                        while let ::core::option::Option::Some(
                            ::core::result::Result::Ok(__field),
                        ) = __reader.next()
                        {
                            if __field.number == 1u32 {
                                if let ::ridl_rt::proto3::Value::Len(__kb) = __field.value {
                                    __k = __kb;
                                }
                            }
                        }
                        __k
                    };
                    let mut __left = __c0;
                    let mut __prev = ::ridl_rt::proto3::Reader::new(buf);
                    while __left > 0usize {
                        match __prev.next() {
                            ::core::option::Option::Some(
                                ::core::result::Result::Ok(__p),
                            ) => {
                                if __p.number == 1u32 {
                                    __left -= 1usize;
                                    if let ::ridl_rt::proto3::Value::Len(__pb) = __p.value {
                                        let __pk = {
                                            let mut __k = &[] as &[::core::primitive::u8];
                                            let mut __reader = ::ridl_rt::proto3::Reader::new(__pb);
                                            while let ::core::option::Option::Some(
                                                ::core::result::Result::Ok(__field),
                                            ) = __reader.next()
                                            {
                                                if __field.number == 1u32 {
                                                    if let ::ridl_rt::proto3::Value::Len(__kb) = __field.value {
                                                        __k = __kb;
                                                    }
                                                }
                                            }
                                            __k
                                        };
                                        if __pk == __k {
                                            return ::core::result::Result::Err(
                                                ::ridl_rt::payload::VerifyError::Contract(::ridl_rt::payload::Violation {
                                                    type_name: ::core::option::Option::Some("Tally"),
                                                    rule: ::ridl_rt::payload::Rule::Unique,
                                                }),
                                            );
                                        }
                                    }
                                }
                            }
                            _ => break,
                        }
                    }
                    __c0 += 1usize;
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
    if __c0 > 3usize {
        return ::core::result::Result::Err(
            ::ridl_rt::payload::VerifyError::Contract(::ridl_rt::payload::Violation {
                type_name: ::core::option::Option::Some("Tally"),
                rule: ::ridl_rt::payload::Rule::Length,
            }),
        );
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_decode_Tally(buf: &[::core::primitive::u8]) -> Tally {
    let mut __f0 = ::std::vec::Vec::new();
    let mut __reader = ::ridl_rt::proto3::Reader::new(buf);
    while let ::core::option::Option::Some(::core::result::Result::Ok(__field)) = __reader
        .next()
    {
        if __field.number == 1u32 {
            if let ::ridl_rt::proto3::Value::Len(__b) = __field.value {
                let mut __k = Tag::new_unchecked(::std::string::String::new());
                let mut __v = Level::new_unchecked(0i64);
                let mut __reader = ::ridl_rt::proto3::Reader::new(__b);
                while let ::core::option::Option::Some(
                    ::core::result::Result::Ok(__field),
                ) = __reader.next()
                {
                    match __field.number {
                        1u32 => {
                            if let ::ridl_rt::proto3::Value::Len(__b) = __field.value {
                                __k = Tag::new_unchecked(
                                    ::std::string::String::from(
                                        ::ridl_rt::proto3::utf8(__b).unwrap_or(""),
                                    ),
                                );
                            }
                        }
                        2u32 => {
                            if let ::ridl_rt::proto3::Value::Varint(__raw) = __field
                                .value
                            {
                                __v = Level::new_unchecked(
                                    ::core::primitive::i64::from(
                                        ::ridl_rt::proto3::narrow_u32(__raw).unwrap_or(0u32),
                                    ),
                                );
                            }
                        }
                        _ => {}
                    }
                }
                __f0.push((__k, __v));
            }
        }
    }
    Tally { entries: __f0 }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for Tally {
    /// The largest proto3 message any legal `Tally` encodes to: 222 bytes.
    const MAX_SIZE: ::core::primitive::usize = 222usize;
    type Buffer = [::core::primitive::u8; 222usize];
    const BUFFER: Self::Buffer = [0u8; 222usize];
    type View<'a> = ::ridl_rt::proto3::Verified<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, ::ridl_rt::proto3::Verified<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let __needed = __ridl_pb_len_Tally(self);
        ::ridl_rt::proto3::check_capacity(__needed, out)?;
        let mut __writer = ::ridl_rt::proto3::Writer::new(out);
        __ridl_pb_encode_Tally(self, &mut __writer)?;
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
        __ridl_pb_verify_Tally(buf)?;
        ::core::result::Result::Ok(::ridl_rt::proto3::Verified::new(buf))
    }
    #[allow(clippy::collapsible_if)]
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::Proto3>,
    ) -> Self {
        __ridl_pb_decode_Tally(::ridl_rt::payload::View::bytes(r.view()))
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_len_InlinePayload(
    value: &InlinePayload,
) -> ::core::primitive::usize {
    let mut __n = 0usize;
    {
        let __s = value.text.as_str();
        __n = __n
            .saturating_add(1usize)
            .saturating_add(
                ::ridl_rt::proto3::varint_len(__s.len() as ::core::primitive::u64),
            )
            .saturating_add(__s.len());
    }
    {
        let __s = value.data.as_slice();
        __n = __n
            .saturating_add(1usize)
            .saturating_add(
                ::ridl_rt::proto3::varint_len(__s.len() as ::core::primitive::u64),
            )
            .saturating_add(__s.len());
    }
    __n
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_encode_InlinePayload(
    value: &InlinePayload,
    writer: &mut ::ridl_rt::proto3::Writer<'_>,
) -> ::core::result::Result<(), ::ridl_rt::payload::EncodeError> {
    {
        let __s = value.text.as_str();
        if __s.chars().count() != 8usize {
            return ::core::result::Result::Err(
                ::ridl_rt::payload::EncodeError::Contract(::ridl_rt::payload::Violation {
                    type_name: ::core::option::Option::Some("InlinePayload"),
                    rule: ::ridl_rt::payload::Rule::Length,
                }),
            );
        }
        writer.tag(1u32, ::ridl_rt::proto3::WireType::Len);
        writer.varint(__s.len() as ::core::primitive::u64);
        writer.bytes(__s.as_bytes());
    }
    {
        let __s = value.data.as_slice();
        if __s.len() < 2usize || __s.len() > 4usize {
            return ::core::result::Result::Err(
                ::ridl_rt::payload::EncodeError::Contract(::ridl_rt::payload::Violation {
                    type_name: ::core::option::Option::Some("InlinePayload"),
                    rule: ::ridl_rt::payload::Rule::Length,
                }),
            );
        }
        writer.tag(2u32, ::ridl_rt::proto3::WireType::Len);
        writer.varint(__s.len() as ::core::primitive::u64);
        writer.bytes(__s);
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_verify_InlinePayload(
    buf: &[::core::primitive::u8],
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    let mut __seen = [false; 2usize];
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
                    ::ridl_rt::proto3::Value::Len(__b) => {
                        let __s = ::ridl_rt::proto3::utf8(__b)
                            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                        (|| -> ::core::result::Result<(), ::ridl_rt::payload::Violation> {
                            let __value = __s;
                            if (__value.chars().count() as ::core::primitive::u64) < 8 {
                                return ::core::result::Result::Err(::ridl_rt::payload::Violation {
                                    type_name: ::core::option::Option::Some("InlinePayload"),
                                    rule: ::ridl_rt::payload::Rule::Length,
                                });
                            }
                            if (__value.chars().count() as ::core::primitive::u64) > 8 {
                                return ::core::result::Result::Err(::ridl_rt::payload::Violation {
                                    type_name: ::core::option::Option::Some("InlinePayload"),
                                    rule: ::ridl_rt::payload::Rule::Length,
                                });
                            }
                            ::core::result::Result::Ok(())
                        })()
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
                    ::ridl_rt::proto3::Value::Len(__b) => {
                        (|| -> ::core::result::Result<(), ::ridl_rt::payload::Violation> {
                            let __value = __b;
                            if (__value.len() as ::core::primitive::u64) < 2 {
                                return ::core::result::Result::Err(::ridl_rt::payload::Violation {
                                    type_name: ::core::option::Option::Some("InlinePayload"),
                                    rule: ::ridl_rt::payload::Rule::Length,
                                });
                            }
                            if (__value.len() as ::core::primitive::u64) > 4 {
                                return ::core::result::Result::Err(::ridl_rt::payload::Violation {
                                    type_name: ::core::option::Option::Some("InlinePayload"),
                                    rule: ::ridl_rt::payload::Rule::Length,
                                });
                            }
                            ::core::result::Result::Ok(())
                        })()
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
    if !__seen[0usize] {
        return ::core::result::Result::Err(
            ::ridl_rt::payload::VerifyError::Structure(
                ::ridl_rt::payload::Malformed::MissingRequired,
            ),
        );
    }
    if !__seen[1usize] {
        return ::core::result::Result::Err(
            ::ridl_rt::payload::VerifyError::Structure(
                ::ridl_rt::payload::Malformed::MissingRequired,
            ),
        );
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_decode_InlinePayload(
    buf: &[::core::primitive::u8],
) -> InlinePayload {
    let mut __f0 = ::std::string::String::new();
    let mut __f1 = ::std::vec::Vec::new();
    let mut __reader = ::ridl_rt::proto3::Reader::new(buf);
    while let ::core::option::Option::Some(::core::result::Result::Ok(__field)) = __reader
        .next()
    {
        match __field.number {
            1u32 => {
                if let ::ridl_rt::proto3::Value::Len(__b) = __field.value {
                    __f0 = ::std::string::String::from(
                        ::ridl_rt::proto3::utf8(__b).unwrap_or(""),
                    );
                }
            }
            2u32 => {
                if let ::ridl_rt::proto3::Value::Len(__b) = __field.value {
                    __f1 = __b.to_vec();
                }
            }
            _ => {}
        }
    }
    InlinePayload {
        text: __f0,
        data: __f1,
    }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for InlinePayload {
    /// The largest proto3 message any legal `InlinePayload` encodes to: 40 bytes.
    const MAX_SIZE: ::core::primitive::usize = 40usize;
    type Buffer = [::core::primitive::u8; 40usize];
    const BUFFER: Self::Buffer = [0u8; 40usize];
    type View<'a> = ::ridl_rt::proto3::Verified<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, ::ridl_rt::proto3::Verified<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let __needed = __ridl_pb_len_InlinePayload(self);
        ::ridl_rt::proto3::check_capacity(__needed, out)?;
        let mut __writer = ::ridl_rt::proto3::Writer::new(out);
        __ridl_pb_encode_InlinePayload(self, &mut __writer)?;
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
        __ridl_pb_verify_InlinePayload(buf)?;
        ::core::result::Result::Ok(::ridl_rt::proto3::Verified::new(buf))
    }
    #[allow(clippy::collapsible_if)]
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::Proto3>,
    ) -> Self {
        __ridl_pb_decode_InlinePayload(::ridl_rt::payload::View::bytes(r.view()))
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_len_ValveSetBothParams(
    value: &ValveSetBothParams,
) -> ::core::primitive::usize {
    let mut __n = 0usize;
    {
        let __s = value.level;
        let __r = __s.get() as ::core::primitive::u64;
        if __r != 0 {
            __n = __n.saturating_add(1usize + ::ridl_rt::proto3::varint_len(__r));
        }
    }
    {
        let __s = value.window;
        let __r = __s.get() as ::core::primitive::u64;
        if __r != 0 {
            __n = __n.saturating_add(1usize + ::ridl_rt::proto3::varint_len(__r));
        }
    }
    __n
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_encode_ValveSetBothParams(
    value: &ValveSetBothParams,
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
    {
        let __s = value.window;
        let __r = __s.get() as ::core::primitive::u64;
        if __r != 0 {
            writer.tag(2u32, ::ridl_rt::proto3::WireType::Varint);
            writer.varint(__r);
        }
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_verify_ValveSetBothParams(
    buf: &[::core::primitive::u8],
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    let mut __seen = [false; 2usize];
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
                        Window::check(&__v)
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
pub(crate) fn __ridl_pb_decode_ValveSetBothParams(
    buf: &[::core::primitive::u8],
) -> ValveSetBothParams {
    let mut __f0 = Level::new_unchecked(0i64);
    let mut __f1 = Window::new_unchecked(0i64);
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
                    __f1 = Window::new_unchecked(
                        ::core::primitive::i64::from(
                            ::ridl_rt::proto3::narrow_u32(__raw).unwrap_or(0u32),
                        ),
                    );
                }
            }
            _ => {}
        }
    }
    ValveSetBothParams {
        level: __f0,
        window: __f1,
    }
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for ValveSetBothParams {
    /// The largest proto3 message any legal `ValveSetBothParams` encodes to: 12 bytes.
    const MAX_SIZE: ::core::primitive::usize = 12usize;
    type Buffer = [::core::primitive::u8; 12usize];
    const BUFFER: Self::Buffer = [0u8; 12usize];
    type View<'a> = ::ridl_rt::proto3::Verified<'a>;
    fn encode<'o>(
        &self,
        out: &'o mut [::core::primitive::u8],
    ) -> ::core::result::Result<
        ::ridl_rt::payload::Encoded<'o, ::ridl_rt::proto3::Verified<'o>>,
        ::ridl_rt::payload::EncodeError,
    > {
        let __needed = __ridl_pb_len_ValveSetBothParams(self);
        ::ridl_rt::proto3::check_capacity(__needed, out)?;
        let mut __writer = ::ridl_rt::proto3::Writer::new(out);
        __ridl_pb_encode_ValveSetBothParams(self, &mut __writer)?;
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
        __ridl_pb_verify_ValveSetBothParams(buf)?;
        ::core::result::Result::Ok(::ridl_rt::proto3::Verified::new(buf))
    }
    #[allow(clippy::collapsible_if)]
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::Proto3>,
    ) -> Self {
        __ridl_pb_decode_ValveSetBothParams(::ridl_rt::payload::View::bytes(r.view()))
    }
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_len_ValveStatusParams(
    _value: &ValveStatusParams,
) -> ::core::primitive::usize {
    0usize
}
#[allow(deprecated, non_snake_case)]
pub(crate) fn __ridl_pb_encode_ValveStatusParams(
    _value: &ValveStatusParams,
    _writer: &mut ::ridl_rt::proto3::Writer<'_>,
) -> ::core::result::Result<(), ::ridl_rt::payload::EncodeError> {
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_verify_ValveStatusParams(
    buf: &[::core::primitive::u8],
) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
    let mut __reader = ::ridl_rt::proto3::Reader::new(buf);
    while let ::core::option::Option::Some(__field) = __reader.next() {
        __field.map_err(::ridl_rt::payload::VerifyError::Structure)?;
    }
    ::core::result::Result::Ok(())
}
#[allow(deprecated, non_snake_case, clippy::collapsible_if)]
pub(crate) fn __ridl_pb_decode_ValveStatusParams(
    _buf: &[::core::primitive::u8],
) -> ValveStatusParams {
    ValveStatusParams {}
}
#[allow(deprecated)]
impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3> for ValveStatusParams {
    /// The largest proto3 message any legal `ValveStatusParams` encodes to: 0 bytes.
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
        let __needed = __ridl_pb_len_ValveStatusParams(self);
        ::ridl_rt::proto3::check_capacity(__needed, out)?;
        let mut __writer = ::ridl_rt::proto3::Writer::new(out);
        __ridl_pb_encode_ValveStatusParams(self, &mut __writer)?;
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
        __ridl_pb_verify_ValveStatusParams(buf)?;
        ::core::result::Result::Ok(::ridl_rt::proto3::Verified::new(buf))
    }
    #[allow(clippy::collapsible_if)]
    fn decode(
        r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::Proto3>,
    ) -> Self {
        __ridl_pb_decode_ValveStatusParams(::ridl_rt::payload::View::bytes(r.view()))
    }
}
/// Descriptor for interface `Cabin`: its catalog, number, name and members, as `ridl_rt::contract::Interface`.
///
/// Its size table in FlatBuffers is `<Cabin as Sizes<FlatBuffers>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
///
/// Its size table in proto3 is `<Cabin as Sizes<Proto3>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
pub struct Cabin;
impl ::ridl_rt::contract::Interface for Cabin {
    const CATALOG: &'static ::ridl_rt::contract::CatalogRef = &::ridl_rt::contract::CatalogRef {
        name: "face.demo",
        hash: ::ridl_rt::contract::CatalogHash([
            115, 3, 67, 141, 190, 222, 197, 236, 118, 226, 142, 13, 41, 239, 233, 110,
            90, 202, 150, 124, 62, 38, 44, 46, 163, 254, 71, 54, 210, 194, 72, 96,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            42, 245, 120, 255, 245, 153, 107, 218, 177, 225, 39, 29, 192, 126, 141, 125,
            161, 72, 35, 254, 3, 136, 102, 74, 220, 82, 144, 239, 54, 186, 14, 92,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(1);
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Cabin";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(1),
            kind: ::ridl_rt::contract::Kind::Signal,
            name: "temperature",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::StrictPeriodic,
                min: ::core::option::Option::Some(::ridl_rt::sample::Duration(10000)),
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(10000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Temperature",
                },
            ],
            streams: &[],
        },
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(2),
            kind: ::ridl_rt::contract::Kind::Event,
            name: "warning",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::Some(::ridl_rt::sample::Duration(100000)),
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(1000000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Warning",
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
            name: "average",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(200000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Window",
                },
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Average",
                },
            ],
            streams: &[],
        },
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Cabin {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Temperature as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
        <Warning as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
        <Window as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64
            + <Average as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Window as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Average as ::ridl_rt::payload::Payload<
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
            <Warning as ::ridl_rt::payload::Payload<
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
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::Proto3> for Cabin {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Temperature as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::Proto3,
        >>::MAX_SIZE as ::core::primitive::u64,
        <Warning as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
        <Window as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64
            + <Average as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Window as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Average as ::ridl_rt::payload::Payload<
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
    const EVENT_SOURCE_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Warning as ::ridl_rt::payload::Payload<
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
pub struct CabinTemperature;
impl ::ridl_rt::contract::Interaction for CabinTemperature {
    type Iface = Cabin;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Cabin as ::ridl_rt::contract::Interface>::MEMBERS[0];
    const ROW: ::core::primitive::usize = 0;
}
impl ::ridl_rt::contract::Signal for CabinTemperature {
    type Payload = Temperature;
    fn init() -> Self::Payload {
        <Temperature as ::core::default::Default>::default()
    }
}
#[doc(hidden)]
pub struct CabinWarning;
impl ::ridl_rt::contract::Interaction for CabinWarning {
    type Iface = Cabin;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Cabin as ::ridl_rt::contract::Interface>::MEMBERS[1];
    const ROW: ::core::primitive::usize = 1;
}
impl ::ridl_rt::contract::Event for CabinWarning {
    type Payload = Warning;
}
#[doc(hidden)]
pub struct CabinSetLevel;
impl ::ridl_rt::contract::Interaction for CabinSetLevel {
    type Iface = Cabin;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Cabin as ::ridl_rt::contract::Interface>::MEMBERS[2];
    const ROW: ::core::primitive::usize = 2;
}
impl ::ridl_rt::contract::Command for CabinSetLevel {
    type Args = Level;
    fn require(args: &Self::Args) -> ::core::result::Result<(), ()> {
        if args.0 < 100 {
            ::core::result::Result::Ok(())
        } else {
            ::core::result::Result::Err(())
        }
    }
}
#[doc(hidden)]
pub struct CabinAverage;
impl ::ridl_rt::contract::Interaction for CabinAverage {
    type Iface = Cabin;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Cabin as ::ridl_rt::contract::Interface>::MEMBERS[3];
    const ROW: ::core::primitive::usize = 3;
}
impl ::ridl_rt::contract::Query for CabinAverage {
    type Args = Window;
    type Reply = Average;
    fn require(args: &Self::Args) -> ::core::result::Result<(), ()> {
        if args.0 > 0 {
            ::core::result::Result::Ok(())
        } else {
            ::core::result::Result::Err(())
        }
    }
    fn ensure(
        _args: &Self::Args,
        reply: &Self::Reply,
    ) -> ::core::result::Result<(), ()> {
        if reply.0 >= 0 {
            ::core::result::Result::Ok(())
        } else {
            ::core::result::Result::Err(())
        }
    }
}
/// Descriptor for interface `Horn`: its catalog, number, name and members, as `ridl_rt::contract::Interface`.
///
/// Its size table in FlatBuffers is `<Horn as Sizes<FlatBuffers>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
///
/// Its size table in proto3 is `<Horn as Sizes<Proto3>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
pub struct Horn;
impl ::ridl_rt::contract::Interface for Horn {
    const CATALOG: &'static ::ridl_rt::contract::CatalogRef = &::ridl_rt::contract::CatalogRef {
        name: "face.demo",
        hash: ::ridl_rt::contract::CatalogHash([
            115, 3, 67, 141, 190, 222, 197, 236, 118, 226, 142, 13, 41, 239, 233, 110,
            90, 202, 150, 124, 62, 38, 44, 46, 163, 254, 71, 54, 210, 194, 72, 96,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            128, 162, 175, 67, 194, 85, 245, 114, 38, 215, 176, 80, 30, 142, 79, 38, 164,
            78, 13, 53, 124, 54, 186, 168, 95, 224, 192, 247, 230, 179, 228, 112,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(2);
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Horn";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(1),
            kind: ::ridl_rt::contract::Kind::Signal,
            name: "active",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::StrictPeriodic,
                min: ::core::option::Option::Some(::ridl_rt::sample::Duration(10000)),
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(10000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Health",
                },
            ],
            streams: &[],
        },
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Horn {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Health as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = 0usize;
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
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::Proto3> for Horn {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Health as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = 0usize;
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
pub struct HornActive;
impl ::ridl_rt::contract::Interaction for HornActive {
    type Iface = Horn;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Horn as ::ridl_rt::contract::Interface>::MEMBERS[0];
    const ROW: ::core::primitive::usize = 0;
}
impl ::ridl_rt::contract::Signal for HornActive {
    type Payload = Health;
    fn init() -> Self::Payload {
        <Health as ::core::default::Default>::default()
    }
}
/// Descriptor for interface `Siren`: its catalog, number, name and members, as `ridl_rt::contract::Interface`.
///
/// Its size table in FlatBuffers is `<Siren as Sizes<FlatBuffers>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
///
/// Its size table in proto3 is `<Siren as Sizes<Proto3>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
pub struct Siren;
impl ::ridl_rt::contract::Interface for Siren {
    const CATALOG: &'static ::ridl_rt::contract::CatalogRef = &::ridl_rt::contract::CatalogRef {
        name: "face.demo",
        hash: ::ridl_rt::contract::CatalogHash([
            115, 3, 67, 141, 190, 222, 197, 236, 118, 226, 142, 13, 41, 239, 233, 110,
            90, 202, 150, 124, 62, 38, 44, 46, 163, 254, 71, 54, 210, 194, 72, 96,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            131, 158, 113, 35, 27, 161, 97, 231, 52, 124, 204, 193, 249, 126, 255, 83,
            159, 151, 245, 206, 145, 98, 53, 104, 237, 228, 217, 133, 104, 134, 239, 87,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(3);
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Siren";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(1),
            kind: ::ridl_rt::contract::Kind::Event,
            name: "tripped",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::Some(::ridl_rt::sample::Duration(100000)),
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(1000000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Warning",
                },
            ],
            streams: &[],
        },
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Siren {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Warning as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = 0usize;
    const EVENT_SOURCE_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Warning as ::ridl_rt::payload::Payload<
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
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::Proto3> for Siren {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Warning as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = 0usize;
    const EVENT_SOURCE_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Warning as ::ridl_rt::payload::Payload<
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
pub struct SirenTripped;
impl ::ridl_rt::contract::Interaction for SirenTripped {
    type Iface = Siren;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Siren as ::ridl_rt::contract::Interface>::MEMBERS[0];
    const ROW: ::core::primitive::usize = 0;
}
impl ::ridl_rt::contract::Event for SirenTripped {
    type Payload = Warning;
}
/// Descriptor for interface `Valve`: its catalog, number, name and members, as `ridl_rt::contract::Interface`.
///
/// Its size table in FlatBuffers is `<Valve as Sizes<FlatBuffers>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
///
/// Its size table in proto3 is `<Valve as Sizes<Proto3>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
pub struct Valve;
impl ::ridl_rt::contract::Interface for Valve {
    const CATALOG: &'static ::ridl_rt::contract::CatalogRef = &::ridl_rt::contract::CatalogRef {
        name: "face.demo",
        hash: ::ridl_rt::contract::CatalogHash([
            115, 3, 67, 141, 190, 222, 197, 236, 118, 226, 142, 13, 41, 239, 233, 110,
            90, 202, 150, 124, 62, 38, 44, 46, 163, 254, 71, 54, 210, 194, 72, 96,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            218, 203, 211, 168, 113, 254, 153, 136, 227, 15, 56, 48, 244, 12, 182, 62,
            199, 238, 27, 112, 253, 75, 110, 38, 170, 210, 199, 108, 235, 50, 240, 134,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(4);
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Valve";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(1),
            kind: ::ridl_rt::contract::Kind::Command,
            name: "open",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(1000000)),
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
            name: "pressure",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(3000000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Window",
                },
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Average",
                },
            ],
            streams: &[],
        },
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(3),
            kind: ::ridl_rt::contract::Kind::Command,
            name: "setBoth",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(1000000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "ValveSetBothParams",
                },
            ],
            streams: &[],
        },
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(4),
            kind: ::ridl_rt::contract::Kind::Query,
            name: "status",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(3000000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "ValveStatusParams",
                },
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Health",
                },
            ],
            streams: &[],
        },
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Valve {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
        <Window as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64
            + <Average as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE as ::core::primitive::u64,
        <ValveSetBothParams as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
        <ValveStatusParams as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64
            + <Health as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Window as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Average as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <ValveSetBothParams as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <ValveStatusParams as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Health as ::ridl_rt::payload::Payload<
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
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::Proto3> for Valve {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
        <Window as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64
            + <Average as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE as ::core::primitive::u64,
        <ValveSetBothParams as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::Proto3,
        >>::MAX_SIZE as ::core::primitive::u64,
        <ValveStatusParams as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::Proto3,
        >>::MAX_SIZE as ::core::primitive::u64
            + <Health as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Window as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Average as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <ValveSetBothParams as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <ValveStatusParams as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Health as ::ridl_rt::payload::Payload<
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
pub struct ValveOpen;
impl ::ridl_rt::contract::Interaction for ValveOpen {
    type Iface = Valve;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Valve as ::ridl_rt::contract::Interface>::MEMBERS[0];
    const ROW: ::core::primitive::usize = 0;
}
impl ::ridl_rt::contract::Command for ValveOpen {
    type Args = Level;
    fn require(_args: &Self::Args) -> ::core::result::Result<(), ()> {
        ::core::result::Result::Ok(())
    }
}
#[doc(hidden)]
pub struct ValvePressure;
impl ::ridl_rt::contract::Interaction for ValvePressure {
    type Iface = Valve;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Valve as ::ridl_rt::contract::Interface>::MEMBERS[1];
    const ROW: ::core::primitive::usize = 1;
}
impl ::ridl_rt::contract::Query for ValvePressure {
    type Args = Window;
    type Reply = Average;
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
pub struct ValveSetBoth;
impl ::ridl_rt::contract::Interaction for ValveSetBoth {
    type Iface = Valve;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Valve as ::ridl_rt::contract::Interface>::MEMBERS[2];
    const ROW: ::core::primitive::usize = 2;
}
impl ::ridl_rt::contract::Command for ValveSetBoth {
    type Args = ValveSetBothParams;
    fn require(_args: &Self::Args) -> ::core::result::Result<(), ()> {
        ::core::result::Result::Ok(())
    }
}
#[doc(hidden)]
pub struct ValveStatus;
impl ::ridl_rt::contract::Interaction for ValveStatus {
    type Iface = Valve;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Valve as ::ridl_rt::contract::Interface>::MEMBERS[3];
    const ROW: ::core::primitive::usize = 3;
}
impl ::ridl_rt::contract::Query for ValveStatus {
    type Args = ValveStatusParams;
    type Reply = Health;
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
/// Descriptor for interface `Wiper`: its catalog, number, name and members, as `ridl_rt::contract::Interface`.
///
/// Its size table in FlatBuffers is `<Wiper as Sizes<FlatBuffers>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
///
/// Its size table in proto3 is `<Wiper as Sizes<Proto3>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
pub struct Wiper;
impl ::ridl_rt::contract::Interface for Wiper {
    const CATALOG: &'static ::ridl_rt::contract::CatalogRef = &::ridl_rt::contract::CatalogRef {
        name: "face.demo",
        hash: ::ridl_rt::contract::CatalogHash([
            115, 3, 67, 141, 190, 222, 197, 236, 118, 226, 142, 13, 41, 239, 233, 110,
            90, 202, 150, 124, 62, 38, 44, 46, 163, 254, 71, 54, 210, 194, 72, 96,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            242, 213, 83, 26, 94, 208, 195, 69, 22, 253, 70, 31, 45, 112, 156, 85, 78,
            24, 164, 100, 146, 240, 247, 46, 201, 198, 21, 250, 63, 206, 232, 75,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(5);
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Wiper";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(1),
            kind: ::ridl_rt::contract::Kind::Fixed,
            name: "blades",
            timing: ::core::option::Option::None,
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Level",
                },
            ],
            streams: &[],
        },
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(2),
            kind: ::ridl_rt::contract::Kind::Signal,
            name: "speed",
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
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Wiper {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        0u64,
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = 0usize;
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
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::Proto3> for Wiper {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        0u64,
        <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = 0usize;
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
pub struct WiperBlades;
impl ::ridl_rt::contract::Interaction for WiperBlades {
    type Iface = Wiper;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Wiper as ::ridl_rt::contract::Interface>::MEMBERS[0];
    const ROW: ::core::primitive::usize = 0;
}
impl ::ridl_rt::contract::Fixed for WiperBlades {
    type Payload = Level;
}
#[doc(hidden)]
pub struct WiperSpeed;
impl ::ridl_rt::contract::Interaction for WiperSpeed {
    type Iface = Wiper;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Wiper as ::ridl_rt::contract::Interface>::MEMBERS[1];
    const ROW: ::core::primitive::usize = 1;
}
impl ::ridl_rt::contract::Signal for WiperSpeed {
    type Payload = Level;
    fn init() -> Self::Payload {
        <Level as ::core::default::Default>::default()
    }
}
/// Descriptor for interface `Zone`: its catalog, number, name and members, as `ridl_rt::contract::Interface`.
///
/// Its size table in FlatBuffers is `<Zone as Sizes<FlatBuffers>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
///
/// Its size table in proto3 is `<Zone as Sizes<Proto3>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
pub struct Zone;
impl ::ridl_rt::contract::Interface for Zone {
    const CATALOG: &'static ::ridl_rt::contract::CatalogRef = &::ridl_rt::contract::CatalogRef {
        name: "face.demo",
        hash: ::ridl_rt::contract::CatalogHash([
            115, 3, 67, 141, 190, 222, 197, 236, 118, 226, 142, 13, 41, 239, 233, 110,
            90, 202, 150, 124, 62, 38, 44, 46, 163, 254, 71, 54, 210, 194, 72, 96,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            174, 162, 72, 162, 231, 109, 108, 152, 16, 2, 223, 50, 21, 0, 173, 96, 244,
            132, 153, 38, 13, 253, 57, 124, 34, 134, 26, 113, 46, 203, 87, 61,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(6);
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Zone";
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
            kind: ::ridl_rt::contract::Kind::Command,
            name: "setLevel",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(1000000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Level",
                },
            ],
            streams: &[],
        },
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(3),
            kind: ::ridl_rt::contract::Kind::Query,
            name: "average",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(3000000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Window",
                },
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Average",
                },
            ],
            streams: &[],
        },
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Zone {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
        <Window as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64
            + <Average as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Window as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Average as ::ridl_rt::payload::Payload<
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
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::Proto3> for Zone {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
        <Window as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64
            + <Average as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Window as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Average as ::ridl_rt::payload::Payload<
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
pub struct ZoneLevel;
impl ::ridl_rt::contract::Interaction for ZoneLevel {
    type Iface = Zone;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Zone as ::ridl_rt::contract::Interface>::MEMBERS[0];
    const ROW: ::core::primitive::usize = 0;
}
impl ::ridl_rt::contract::Signal for ZoneLevel {
    type Payload = Level;
    fn init() -> Self::Payload {
        <Level as ::core::default::Default>::default()
    }
}
#[doc(hidden)]
pub struct ZoneSetLevel;
impl ::ridl_rt::contract::Interaction for ZoneSetLevel {
    type Iface = Zone;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Zone as ::ridl_rt::contract::Interface>::MEMBERS[1];
    const ROW: ::core::primitive::usize = 1;
}
impl ::ridl_rt::contract::Command for ZoneSetLevel {
    type Args = Level;
    fn require(_args: &Self::Args) -> ::core::result::Result<(), ()> {
        ::core::result::Result::Ok(())
    }
}
#[doc(hidden)]
pub struct ZoneAverage;
impl ::ridl_rt::contract::Interaction for ZoneAverage {
    type Iface = Zone;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Zone as ::ridl_rt::contract::Interface>::MEMBERS[2];
    const ROW: ::core::primitive::usize = 2;
}
impl ::ridl_rt::contract::Query for ZoneAverage {
    type Args = Window;
    type Reply = Average;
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
/// Descriptor for interface `ZoneLog`: its catalog, number, name and members, as `ridl_rt::contract::Interface`.
///
/// Its size table in FlatBuffers is `<ZoneLog as Sizes<FlatBuffers>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
///
/// Its size table in proto3 is `<ZoneLog as Sizes<Proto3>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
pub struct ZoneLog;
impl ::ridl_rt::contract::Interface for ZoneLog {
    const CATALOG: &'static ::ridl_rt::contract::CatalogRef = &::ridl_rt::contract::CatalogRef {
        name: "face.demo",
        hash: ::ridl_rt::contract::CatalogHash([
            115, 3, 67, 141, 190, 222, 197, 236, 118, 226, 142, 13, 41, 239, 233, 110,
            90, 202, 150, 124, 62, 38, 44, 46, 163, 254, 71, 54, 210, 194, 72, 96,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            233, 99, 191, 191, 205, 220, 170, 243, 134, 139, 174, 19, 140, 240, 96, 58,
            119, 78, 148, 240, 227, 169, 74, 33, 193, 209, 20, 204, 253, 186, 128, 113,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(7);
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "ZoneLog";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(1),
            kind: ::ridl_rt::contract::Kind::Signal,
            name: "recent",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::StrictPeriodic,
                min: ::core::option::Option::Some(::ridl_rt::sample::Duration(10000)),
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(10000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Log",
                },
            ],
            streams: &[],
        },
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(2),
            kind: ::ridl_rt::contract::Kind::Command,
            name: "record",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(1000000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Log",
                },
            ],
            streams: &[],
        },
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(3),
            kind: ::ridl_rt::contract::Kind::Query,
            name: "recall",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(200000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Window",
                },
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Log",
                },
            ],
            streams: &[],
        },
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(4),
            kind: ::ridl_rt::contract::Kind::Query,
            name: "tally",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(200000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Window",
                },
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Tally",
                },
            ],
            streams: &[],
        },
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for ZoneLog {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Log as ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers>>::MAX_SIZE
            as ::core::primitive::u64,
        <Log as ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers>>::MAX_SIZE
            as ::core::primitive::u64,
        <Window as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64
            + <Log as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE as ::core::primitive::u64,
        <Window as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64
            + <Tally as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Log as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Window as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Log as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Window as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Tally as ::ridl_rt::payload::Payload<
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
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::Proto3> for ZoneLog {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Log as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
        <Log as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
        <Window as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64
            + <Log as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
                as ::core::primitive::u64,
        <Window as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64
            + <Tally as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Log as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE,
            <Window as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Log as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE,
            <Window as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Tally as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE,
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
pub struct ZoneLogRecent;
impl ::ridl_rt::contract::Interaction for ZoneLogRecent {
    type Iface = ZoneLog;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<ZoneLog as ::ridl_rt::contract::Interface>::MEMBERS[0];
    const ROW: ::core::primitive::usize = 0;
}
impl ::ridl_rt::contract::Signal for ZoneLogRecent {
    type Payload = Log;
    fn init() -> Self::Payload {
        <Log as ::core::default::Default>::default()
    }
}
#[doc(hidden)]
pub struct ZoneLogRecord;
impl ::ridl_rt::contract::Interaction for ZoneLogRecord {
    type Iface = ZoneLog;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<ZoneLog as ::ridl_rt::contract::Interface>::MEMBERS[1];
    const ROW: ::core::primitive::usize = 1;
}
impl ::ridl_rt::contract::Command for ZoneLogRecord {
    type Args = Log;
    fn require(_args: &Self::Args) -> ::core::result::Result<(), ()> {
        ::core::result::Result::Ok(())
    }
}
#[doc(hidden)]
pub struct ZoneLogRecall;
impl ::ridl_rt::contract::Interaction for ZoneLogRecall {
    type Iface = ZoneLog;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<ZoneLog as ::ridl_rt::contract::Interface>::MEMBERS[2];
    const ROW: ::core::primitive::usize = 2;
}
impl ::ridl_rt::contract::Query for ZoneLogRecall {
    type Args = Window;
    type Reply = Log;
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
pub struct ZoneLogTally;
impl ::ridl_rt::contract::Interaction for ZoneLogTally {
    type Iface = ZoneLog;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<ZoneLog as ::ridl_rt::contract::Interface>::MEMBERS[3];
    const ROW: ::core::primitive::usize = 3;
}
impl ::ridl_rt::contract::Query for ZoneLogTally {
    type Args = Window;
    type Reply = Tally;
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
/// Descriptor for interface `ZonePayload`: its catalog, number, name and members, as `ridl_rt::contract::Interface`.
///
/// Its size table in FlatBuffers is `<ZonePayload as Sizes<FlatBuffers>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
///
/// Its size table in proto3 is `<ZonePayload as Sizes<Proto3>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
pub struct ZonePayload;
impl ::ridl_rt::contract::Interface for ZonePayload {
    const CATALOG: &'static ::ridl_rt::contract::CatalogRef = &::ridl_rt::contract::CatalogRef {
        name: "face.demo",
        hash: ::ridl_rt::contract::CatalogHash([
            115, 3, 67, 141, 190, 222, 197, 236, 118, 226, 142, 13, 41, 239, 233, 110,
            90, 202, 150, 124, 62, 38, 44, 46, 163, 254, 71, 54, 210, 194, 72, 96,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            70, 192, 208, 34, 189, 75, 213, 103, 0, 248, 244, 158, 179, 244, 191, 157,
            78, 77, 205, 107, 60, 2, 222, 196, 236, 234, 194, 174, 141, 113, 18, 130,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(8);
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "ZonePayload";
    const MEMBERS: &'static [::ridl_rt::contract::Member] = &[
        ::ridl_rt::contract::Member {
            ordinal: ::ridl_rt::contract::Ordinal(1),
            kind: ::ridl_rt::contract::Kind::Query,
            name: "read",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(200000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Window",
                },
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "InlinePayload",
                },
            ],
            streams: &[],
        },
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for ZonePayload {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Window as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64
            + <InlinePayload as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Window as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <InlinePayload as ::ridl_rt::payload::Payload<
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
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::Proto3> for ZonePayload {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Window as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64
            + <InlinePayload as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Window as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <InlinePayload as ::ridl_rt::payload::Payload<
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
pub struct ZonePayloadRead;
impl ::ridl_rt::contract::Interaction for ZonePayloadRead {
    type Iface = ZonePayload;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<ZonePayload as ::ridl_rt::contract::Interface>::MEMBERS[0];
    const ROW: ::core::primitive::usize = 0;
}
impl ::ridl_rt::contract::Query for ZonePayloadRead {
    type Args = Window;
    type Reply = InlinePayload;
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
/// Descriptor for service `Panel`: its catalog, number, name and members, as `ridl_rt::contract::Interface`.
///
/// Its size table in FlatBuffers is `<Panel as Sizes<FlatBuffers>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
///
/// Its size table in proto3 is `<Panel as Sizes<Proto3>>`: the space each member reserves, and the largest buffer a call or an event of this interface needs.
pub struct Panel;
impl ::ridl_rt::contract::Interface for Panel {
    const CATALOG: &'static ::ridl_rt::contract::CatalogRef = &::ridl_rt::contract::CatalogRef {
        name: "face.demo",
        hash: ::ridl_rt::contract::CatalogHash([
            115, 3, 67, 141, 190, 222, 197, 236, 118, 226, 142, 13, 41, 239, 233, 110,
            90, 202, 150, 124, 62, 38, 44, 46, 163, 254, 71, 54, 210, 194, 72, 96,
        ]),
    };
    const HASH: ::core::option::Option<::ridl_rt::contract::InterfaceHash> = ::core::option::Option::Some(
        ::ridl_rt::contract::InterfaceHash([
            126, 217, 63, 121, 182, 156, 219, 91, 32, 67, 122, 178, 16, 9, 84, 239, 33,
            48, 50, 15, 40, 130, 246, 121, 142, 24, 148, 213, 9, 224, 173, 72,
        ]),
    );
    const NUMBER: ::ridl_rt::contract::InterfaceNo = ::ridl_rt::contract::InterfaceNo(9);
    const PROVISIONAL: ::core::primitive::bool = true;
    const NAME: &'static ::core::primitive::str = "Panel";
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
            name: "tripped",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::Some(::ridl_rt::sample::Duration(100000)),
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(1000000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Warning",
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
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(1000000)),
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
            name: "average",
            timing: ::core::option::Option::Some(::ridl_rt::contract::Timing {
                mode: ::ridl_rt::contract::TimingMode::Range,
                min: ::core::option::Option::None,
                max: ::core::option::Option::Some(::ridl_rt::sample::Duration(3000000)),
            }),
            payloads: &[
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Window",
                },
                ::ridl_rt::contract::PayloadInfo {
                    type_name: "Average",
                },
            ],
            streams: &[],
        },
    ];
}
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::FlatBuffers> for Panel {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
        <Warning as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64,
        <Window as ::ridl_rt::payload::Payload<
            ::ridl_rt::encoding::FlatBuffers,
        >>::MAX_SIZE as ::core::primitive::u64
            + <Average as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Window as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::FlatBuffers,
            >>::MAX_SIZE,
            <Average as ::ridl_rt::payload::Payload<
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
            <Warning as ::ridl_rt::payload::Payload<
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
impl ::ridl_rt::contract::Sizes<::ridl_rt::encoding::Proto3> for Panel {
    const RESERVATIONS: &'static [::core::primitive::u64] = &[
        <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
        <Warning as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
        <Level as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64,
        <Window as ::ridl_rt::payload::Payload<::ridl_rt::encoding::Proto3>>::MAX_SIZE
            as ::core::primitive::u64
            + <Average as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE as ::core::primitive::u64,
    ];
    const MAX_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Level as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Window as ::ridl_rt::payload::Payload<
                ::ridl_rt::encoding::Proto3,
            >>::MAX_SIZE,
            <Average as ::ridl_rt::payload::Payload<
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
    const EVENT_SOURCE_BUFFER_SIZE: ::core::primitive::usize = {
        let sizes = [
            <Warning as ::ridl_rt::payload::Payload<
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
pub struct PanelLevel;
impl ::ridl_rt::contract::Interaction for PanelLevel {
    type Iface = Panel;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Panel as ::ridl_rt::contract::Interface>::MEMBERS[0];
    const ROW: ::core::primitive::usize = 0;
}
impl ::ridl_rt::contract::Signal for PanelLevel {
    type Payload = Level;
    fn init() -> Self::Payload {
        <Level as ::core::default::Default>::default()
    }
}
#[doc(hidden)]
pub struct PanelTripped;
impl ::ridl_rt::contract::Interaction for PanelTripped {
    type Iface = Panel;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Panel as ::ridl_rt::contract::Interface>::MEMBERS[1];
    const ROW: ::core::primitive::usize = 1;
}
impl ::ridl_rt::contract::Event for PanelTripped {
    type Payload = Warning;
}
#[doc(hidden)]
pub struct PanelSetLevel;
impl ::ridl_rt::contract::Interaction for PanelSetLevel {
    type Iface = Panel;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Panel as ::ridl_rt::contract::Interface>::MEMBERS[2];
    const ROW: ::core::primitive::usize = 2;
}
impl ::ridl_rt::contract::Command for PanelSetLevel {
    type Args = Level;
    fn require(_args: &Self::Args) -> ::core::result::Result<(), ()> {
        ::core::result::Result::Ok(())
    }
}
#[doc(hidden)]
pub struct PanelAverage;
impl ::ridl_rt::contract::Interaction for PanelAverage {
    type Iface = Panel;
    const MEMBER: &'static ::ridl_rt::contract::Member = &<Panel as ::ridl_rt::contract::Interface>::MEMBERS[3];
    const ROW: ::core::primitive::usize = 3;
}
impl ::ridl_rt::contract::Query for PanelAverage {
    type Args = Window;
    type Reply = Average;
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
/// The cabin climate controller. It publishes the cabin [Temperature] and
/// takes a control [Level].
///
///The generated interaction face of interface `Cabin`.
///
/// # See also
///
/// - [Horn](crate::face::demo::horn)
///
/// Available since 1.0.
#[allow(clippy::module_inception)]
pub mod cabin {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct SetLevelCorrelation(pub ::ridl_rt::port::Correlation);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct AverageCorrelation(pub ::ridl_rt::port::Correlation);
    #[track_caller]
    fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
        let expected = <super::Cabin as ::ridl_rt::contract::Interface>::CATALOG;
        if *found != *expected {
            ::core::panic!(
                "the face of interface `Cabin` was generated from catalog {:?}, but the port is attached to catalog {:?}",
                expected, found
            );
        }
    }
    ///Starts delivery of one event of interface `Cabin`: one method per event, implemented by `Client` and by `blocking::Client`. A trait rather than inherent methods so that a member of the interface may be named `subscribe<Event>`; `prelude` brings it into scope anonymously.
    pub trait Subscribe {
        ///Starts delivery of event `warning`.
        fn subscribe_warning(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::SubscribeError>;
    }
    ///The consumer face of interface `Cabin`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `next_event` is `ridl_rt::face::Events`'s and `subscribe_<event>` is this module's `Subscribe`'s, all in scope through `prelude`.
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
        super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        /// The cabin temperature, read from [Cabin.average](crate::face::demo::cabin::Client::average)'s source sensor.
        ///
        ///Reads signal `temperature` and returns its value with the provenance, the freshness and the envelope the runtime resolved. Before the first publication, and when the channel is invalidated with no prior publication, there is no payload to check and the value is the channel's init value, under `Provenance::Init` or `Provenance::Invalid(Cause::Declared)` respectively (ridl §4.4, §4.5). A payload that fails its check is reported as `Provenance::Invalid` with the detection; the runtime keeps the last good value, or the init value when there is none (`SignalReader::check_with`).
        ///
        /// # Rules
        ///
        /// - period 10000 us
        pub fn temperature(
            &self,
        ) -> ::core::result::Result<
            ::ridl_rt::sample::Sample<super::Temperature>,
            ::ridl_rt::port::ReadError,
        > {
            let mut __buf = <super::Temperature as ::ridl_rt::payload::Payload<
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
                        <super::CabinTemperature as ::ridl_rt::contract::Signal>::init(),
                        raw.provenance,
                    )
                }
                _ => {
                    match ::ridl_rt::payload::Ref::<
                        super::Temperature,
                        P::Encoding,
                    >::verify(&buf[..raw.len]) {
                        Ok(checked) => (checked.decode(), raw.provenance),
                        Err(error) => {
                            (
                                <super::CabinTemperature as ::ridl_rt::contract::Signal>::init(),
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
        /// Sets the control level.
        ///
        /// Sends command `setLevel` and returns its future. The call is sent when this method runs, not when the future is first polled, and the future resolves on the outcome. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 50000 us
        /// - require `level < 100`
        ///
        /// # Parameters
        ///
        /// - `level`: The level to hold.
        ///   - range 0 ..= 100
        pub fn set_level(&mut self, level: super::Level) -> SetLevelCall<'_, P> {
            let __arg = level;
            let deadline = <super::CabinSetLevel as ::ridl_rt::contract::Interaction>::MEMBER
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
        /// The average cabin temperature over a window of samples.
        ///
        /// Sends query `average` and returns its future. The call is sent when this method runs, not when the future is first polled, and the future resolves on the outcome. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 200000 us
        /// - require `window > 0`
        /// - ensure `result >= 0`
        ///
        /// # Parameters
        ///
        /// - `window`
        ///   - range 0 ..= 100000
        ///
        /// Available since 1.1.
        pub fn average(&mut self, window: super::Window) -> AverageCall<'_, P> {
            let __arg = window;
            let deadline = <super::CabinAverage as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.now().0.saturating_add(max.0),
                ));
            let phase = match send_average(&mut self.port, self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            &mut self.port,
                            correlation.0,
                            deadline,
                        );
                    }
                    AveragePhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => AveragePhase::Unsent(__arg),
                Err(error) => AveragePhase::Failed(error),
            };
            AverageCall {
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
        super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Port = P;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Cabin as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Cabin` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: P) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            <super::Cabin as __ridl_face::__RidlFace<
                P::Encoding,
            >>::register_checks(
                &port,
                <super::Cabin as ::ridl_rt::contract::Interface>::NUMBER,
            );
            Client {
                port,
                iface: <super::Cabin as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Interface = super::Cabin;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {}
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Events for Client<P>
    where
        super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Next<'a> = NextEvent<'a, P> where Self: 'a;
        /// Takes the next occurrence of any subscribed event of interface `Cabin`, routed to its variant by ordinal, as a future: it resolves when an occurrence is waiting and is `Pending` while none is. One method serves every event, because the payload type is not known until the occurrence's ordinal is read. The future holds this client's port until it is dropped.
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
        super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        /// A warning the controller raises.
        ///
        ///Starts delivery of event `warning`.
        ///
        /// # Rules
        ///
        /// - interval 100000 ..= 1000000 us
        fn subscribe_warning(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::SubscribeError> {
            self.port.subscribe(self.iface, &[::ridl_rt::contract::Ordinal(2u32)])
        }
    }
    ///One occurrence of an event of interface `Cabin`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Event {
        ///An occurrence of event `warning`.
        Warning(::ridl_rt::sample::Occurrence<super::Warning>),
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
        super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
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
        super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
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
    ///The future of query `average`, returned by `Client::average`. It resolves to the decoded reply, or the outcome the provider settled; to `ClientError::Send` when the call was not sent, including `SendError::Busy` when no slot was free within the call's bound; and, once the call was sent, only to the outcome the port returns. The future hands the call's deadline to the port with `Caller::expire_at` when it sends, and the port decides when the call is lost and which expired outcome it then returns. Each poll registers its interest, reads the port once, and returns. Dropping the future while it waits for its outcome calls `Caller::forget` on the call; a future that has taken its outcome has already done so. Polling it again after it resolved panics.
    #[must_use = "the query was sent, or waits for a slot; its outcome is taken only when the future is polled"]
    pub struct AverageCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: AveragePhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum AveragePhase {
        Unsent(super::Window),
        Waiting(AverageCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > AverageCall<'_, P>
    where
        super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn expired(&self) -> bool {
            self.deadline.is_some_and(|deadline| self.port.now() > deadline)
        }
        #[cfg(feature = "std")]
        fn sent(&self) -> bool {
            matches!(self.phase, AveragePhase::Waiting(_))
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for AverageCall<'_, P>
    where
        super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<
            super::Average,
            ::ridl_rt::error::ClientError,
        >;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, AveragePhase::Done) {
                    AveragePhase::Done => panic!("`AverageCall` polled after completion"),
                    AveragePhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    AveragePhase::Unsent(__arg) => {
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
                        match send_average(&mut *this.port, this.iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = this.deadline {
                                    this.port.expire_at(correlation.0, deadline);
                                }
                                this.phase = AveragePhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = AveragePhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    AveragePhase::Waiting(correlation) => {
                        this.port
                            .wake_on(
                                ::ridl_rt::port::Interest::Outcome(correlation.0),
                                cx.waker(),
                            );
                        let outcome = match poll_average_reply(
                            &mut *this.port,
                            correlation,
                        ) {
                            Ok(Some(outcome)) => {
                                outcome.map_err(::ridl_rt::error::ClientError::Call)
                            }
                            Err(error) => Err(::ridl_rt::error::ClientError::Read(error)),
                            Ok(None) => {
                                this.phase = AveragePhase::Waiting(correlation);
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
    > ::core::ops::Drop for AverageCall<'_, P> {
        fn drop(&mut self) {
            if let AveragePhase::Waiting(correlation) = &self.phase {
                self.port.forget(correlation.0);
            }
        }
    }
    ///The future of `ridl_rt::face::Events::next_event` on the `Client` of interface `Cabin`. Each poll registers its interest in the interface's events, reads the queue once, and returns: an occurrence resolves it, and a read failure resolves it with that failure. It can be polled again after it resolved, for the next occurrence.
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
        super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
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
        super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = level;
        <super::CabinSetLevel as ::ridl_rt::contract::Command>::require(__arg)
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
        super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        port.ack(correlation.0)
    }
    pub(crate) fn send_average<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        window: &super::Window,
    ) -> ::core::result::Result<AverageCorrelation, ::ridl_rt::port::SendError>
    where
        super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = window;
        <super::CabinAverage as ::ridl_rt::contract::Query>::require(__arg)
            .map_err(|()| {
                ::ridl_rt::port::SendError::Contract(
                    ::ridl_rt::error::Contract::PreconditionFailed,
                )
            })?;
        let mut __buf = <super::Window as ::ridl_rt::payload::Payload<
            P::Encoding,
        >>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let bytes = match ::ridl_rt::payload::Ref::<
            super::Window,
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
                    "encoding `Window` needs {} bytes and the argument buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                    needed, available
                )
            }
            Err(_) => unreachable!("encoding `Window` failed"),
        };
        __port
            .query(
                __iface,
                ::ridl_rt::contract::Ordinal(4u32),
                bytes,
                ::core::option::Option::None,
            )
            .map(AverageCorrelation)
    }
    pub(crate) fn poll_average_reply<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller,
    >(
        port: &mut P,
        correlation: AverageCorrelation,
    ) -> ::core::result::Result<
        ::core::option::Option<
            ::core::result::Result<super::Average, ::ridl_rt::error::CallError>,
        >,
        ::ridl_rt::port::ReadError,
    >
    where
        super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let mut __buf = <super::Average as ::ridl_rt::payload::Payload<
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
                            super::Average,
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
        super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let mut __buf = <super::Cabin as ::ridl_rt::contract::Sizes<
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
        <super::Cabin as __ridl_face::__RidlFace<
            P::Encoding,
        >>::decode_event(&occurrence, &buf[..occurrence.len])
            .map(Some)
    }
    ///Stages the invalid state of one signal of interface `Cabin`: one method per signal, implemented by `Publisher`. A trait rather than inherent methods so that a member of the interface may be named `invalidate<Signal>`; `prelude` brings it into scope anonymously.
    pub trait Invalidate {
        ///Stages the invalid state for signal `temperature`, with `Cause::Declared`. It is published by `commit`.
        fn invalidate_temperature(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError>;
    }
    ///The provider face of interface `Cabin`'s signals and events. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `commit` is `ridl_rt::face::Publish`'s and `invalidate_<signal>` is this module's `Invalidate`'s, all in scope through `prelude`.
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
        super::Cabin: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        /// The cabin temperature, read from [Cabin.average](crate::face::demo::cabin::Client::average)'s source sensor.
        ///
        ///Stages a new value for signal `temperature`. It is published by `commit`.
        ///
        /// # Rules
        ///
        /// - period 10000 us
        pub fn temperature(
            &mut self,
            value: super::Temperature,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError> {
            let mut __buf = <super::Temperature as ::ridl_rt::payload::Payload<
                W::Encoding,
            >>::BUFFER;
            let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
                &mut __buf,
            );
            let bytes = match ::ridl_rt::payload::Ref::<
                super::Temperature,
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
                        "encoding `Temperature` needs {} bytes and the payload buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                        needed, available
                    )
                }
                Err(_) => unreachable!("encoding `Temperature` failed"),
            };
            self.port.set(self.iface, ::ridl_rt::contract::Ordinal(1u32), bytes)
        }
        /// A warning the controller raises.
        ///
        ///Raises one occurrence of event `warning`.
        ///
        /// # Rules
        ///
        /// - interval 100000 ..= 1000000 us
        pub fn warning(
            &mut self,
            value: super::Warning,
        ) -> ::core::result::Result<(), ::ridl_rt::port::RaiseError> {
            let mut __buf = <super::Warning as ::ridl_rt::payload::Payload<
                W::Encoding,
            >>::BUFFER;
            let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
                &mut __buf,
            );
            let bytes = match ::ridl_rt::payload::Ref::<
                super::Warning,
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
                        "encoding `Warning` needs {} bytes and the payload buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                        needed, available
                    )
                }
                Err(_) => unreachable!("encoding `Warning` failed"),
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
        super::Cabin: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        type Port = W;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Cabin as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Cabin` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: W) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            Publisher {
                port,
                iface: <super::Cabin as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > ::ridl_rt::face::Face for Publisher<W>
    where
        super::Cabin: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        type Interface = super::Cabin;
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > ::ridl_rt::face::ProviderFace for Publisher<W>
    where
        super::Cabin: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<W::Encoding>,
    {}
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > ::ridl_rt::face::Publish for Publisher<W>
    where
        super::Cabin: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        /// Publishes the staged signal changes: every change staged
        /// through this publisher and through each of its views when
        /// this is the publisher of its interface, and only the
        /// changes staged under this instance's interface number
        /// when this is the view of one instance.
        fn commit(&mut self) {
            if self.iface == <super::Cabin as ::ridl_rt::contract::Interface>::NUMBER {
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
        super::Cabin: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        fn invalidate_temperature(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError> {
            self.port.invalidate(self.iface, ::ridl_rt::contract::Ordinal(1u32))
        }
    }
    /// What an application implements to serve interface `Cabin`'s calls.
    ///
    /// An argument is taken by reference because `serve` reads it again when it evaluates a query's `ensure` clauses.
    pub trait Provider {
        /// Sets the control level.
        ///
        ///Serves command `setLevel`. It returns nothing: a command has no failure the application reports (ridl §6.1). Arguments that break their typl constraints or the `require` clauses never reach it.
        ///
        /// # Rules
        ///
        /// - response within 50000 us
        /// - require `level < 100`
        ///
        /// # Parameters
        ///
        /// - `level`: The level to hold.
        ///   - range 0 ..= 100
        fn set_level(&mut self, level: &super::Level);
        /// The average cabin temperature over a window of samples.
        ///
        ///Serves query `average`. A reply that breaks an `ensure` clause is discarded by `serve`, which settles `ContractBroken` instead.
        ///
        /// # Rules
        ///
        /// - response within 200000 us
        /// - require `window > 0`
        /// - ensure `result >= 0`
        ///
        /// # Parameters
        ///
        /// - `window`
        ///   - range 0 ..= 100000
        ///
        /// Available since 1.1.
        fn average(&mut self, window: &super::Window) -> super::Average;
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
        super::Cabin: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        if buf.len()
            < <super::Cabin as ::ridl_rt::contract::Sizes<H::Encoding>>::MAX_BUFFER_SIZE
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
                        != <super::Cabin as ::ridl_rt::contract::Interface>::NUMBER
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
                        <super::Cabin as __ridl_face::__RidlFace<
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
    /// Serves interface `Cabin`'s commands and queries with `p`, over the handler port `h`, and returns the future that does the serving. `Handler::serve` is called with the interface's command and query ordinals when this function runs; a refusal is a future that is ready with `ProviderError::Serve`. Each poll of the future registers its interest in the interface's claims, then takes and settles the claims the handler has, at most 32 in one poll, so that one poll does not hold a single-threaded executor while callers keep sending. A poll that took 32 claims wakes the future's waker and is `Pending`, so the executor polls it again after other tasks have run; a poll that found no claim left before 32 is `Pending` without waking it. Under `ridl_rt::task::noop_waker` that wake is discarded, so a frame loop that polls the future once per frame settles at most 32 claims per frame; a frame loop that polls with `ridl_rt::task::flag_waker` polls again while its flag was set, up to the loop's own limit of polls per frame. The future resolves only when the handler port fails, to `ProviderError::Claim`; every claim settled before the failure stays settled. `h` is held by value and `p` by `&mut` until the future is dropped.
    ///
    /// # Panics
    ///
    /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before `Handler::serve` is called. A program that must not panic makes the same comparison first, `h.catalog() == <Cabin as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Cabin` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
    #[track_caller]
    pub fn serve<H, P>(mut h: H, p: &mut P) -> Serve<'_, H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
        super::Cabin: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        check_catalog(::ridl_rt::port::Attached::catalog(&h));
        let state = match h
            .serve(
                <super::Cabin as ::ridl_rt::contract::Interface>::NUMBER,
                &[::ridl_rt::contract::Ordinal(3u32), ::ridl_rt::contract::Ordinal(4u32)],
            )
        {
            Ok(()) => ServeState::Serving,
            Err(error) => ServeState::Refused(error),
        };
        Serve {
            handler: h,
            provider: p,
            buf: <super::Cabin as ::ridl_rt::contract::Sizes<H::Encoding>>::CLAIM_BUFFER,
            state,
        }
    }
    ///The future `serve` returns over interface `Cabin`. It holds the handler, the provider, and the claim buffer of `<Cabin as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the encoding the handler port carries. It never resolves to `Ok`, and polling it again after it resolved panics.
    #[must_use = "claims are served only while the future is polled"]
    pub struct Serve<
        'a,
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    >
    where
        super::Cabin: ::ridl_rt::contract::Sizes<H::Encoding>,
    {
        handler: H,
        provider: &'a mut P,
        buf: <super::Cabin as ::ridl_rt::contract::Sizes<H::Encoding>>::ClaimBuffer,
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
        super::Cabin: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
    {}
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    > ::core::future::Future for Serve<'_, H, P>
    where
        super::Cabin: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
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
                                <super::Cabin as ::ridl_rt::contract::Interface>::NUMBER,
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
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Cabin
    where
        super::Cabin: ::ridl_rt::contract::Sizes<E>,
        super::Temperature: ::ridl_rt::payload::Payload<E>,
        super::Warning: ::ridl_rt::payload::Payload<E>,
        super::Level: ::ridl_rt::payload::Payload<E>,
        super::Window: ::ridl_rt::payload::Payload<E>,
        super::Average: ::ridl_rt::payload::Payload<E>,
    {
        fn register_checks<P: ::ridl_rt::port::SignalReader>(
            port: &P,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) {
            ::ridl_rt::port::SignalReader::check_with(
                port,
                iface,
                ::ridl_rt::contract::Ordinal(1u32),
                ::ridl_rt::payload::check::<super::Temperature, E>,
            );
        }
        fn decode_event(
            occurrence: &::ridl_rt::port::RawOccurrence,
            bytes: &[u8],
        ) -> ::core::result::Result<Event, ::ridl_rt::port::ReadError> {
            match occurrence.ord {
                ::ridl_rt::contract::Ordinal(2u32) => {
                    Ok(
                        Event::Warning(::ridl_rt::sample::Occurrence {
                            payload: match ::ridl_rt::payload::Ref::<
                                super::Warning,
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
                            match <super::CabinSetLevel as ::ridl_rt::contract::Command>::require(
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
                        super::Window,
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
                            match <super::CabinAverage as ::ridl_rt::contract::Query>::require(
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
                                    let reply = Provider::average(&mut *p, &__arg);
                                    match <super::CabinAverage as ::ridl_rt::contract::Query>::ensure(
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
                                                super::Average,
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
                                                        "encoding `Average` needs {} bytes and the dispatch buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                                                        needed, available
                                                    )
                                                }
                                                Err(_) => unreachable!("encoding `Average` failed"),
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
    ///The traits a consumer of interface `Cabin`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `next_event`, `subscribe_<event>`, `commit`, `invalidate_<signal>`, `with_timeout`, `set_timeout` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
        pub use ::ridl_rt::face::Events;
        pub use super::Subscribe as _;
        pub use ::ridl_rt::face::Publish;
        pub use super::Invalidate as _;
        #[cfg(feature = "std")]
        pub use ::ridl_rt::face::Timeout;
    }
    ///The blocking face of interface `Cabin`, under the crate's `std` feature: `Client`, and `serve` when the interface declares a command or a query, as `ridl_rt::task::block_on` over the async face's futures, each bounded by a timeout. What a call does is the future's; this module adds the thread's wait and the timeout.
    #[cfg(feature = "std")]
    pub mod blocking {
        fn __deadline_after(
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::option::Option<::std::time::Instant> {
            timeout.and_then(|timeout| ::std::time::Instant::now().checked_add(timeout))
        }
        ///The blocking consumer face of interface `Cabin`: the async `Client` with a timeout, over the same ports. Every call is `ridl_rt::task::block_on` over the async call's future, so a call parks the calling thread until its outcome or this client's timeout. The port measures the bound of a sent call and ends the call with the expired outcome when it decides that the call is lost; a runtime that also wakes the waiter then ends a blocking call with no client timeout. `ridl-loopback` expires a call only when it is read and wakes nobody when its clock is advanced, so over it a call that no provider serves returns only at this client's timeout. The timeout is `None` until `with_timeout` or `set_timeout` sets it, and with none a call returns only with its outcome, or with the expired outcome of a port that decides the call is lost and wakes the waiter. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `with_timeout` and `set_timeout` are `ridl_rt::face::Timeout`'s, `next_event` is `ridl_rt::face::Events`'s and `subscribe_<event>` is the parent module's `Subscribe`'s, all in scope through the parent module's `prelude`.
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
            super::super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            /// The cabin temperature, read from [Cabin.average](crate::face::demo::cabin::Client::average)'s source sensor.
            ///
            ///Reads signal `temperature`, as `Client::temperature` does: a read never waits.
            ///
            /// # Rules
            ///
            /// - period 10000 us
            pub fn temperature(
                &self,
            ) -> ::core::result::Result<
                ::ridl_rt::sample::Sample<super::super::Temperature>,
                ::ridl_rt::port::ReadError,
            > {
                super::Client::temperature(&self.inner)
            }
            /// Sets the control level.
            ///
            ///Sends command `setLevel` and waits for its outcome, as `block_on` over `Client::set_level`. At this client's timeout a call that was never sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, and one that was sent is `Transport::Undelivered`, which this client answers because its timeout ended the wait; the port may expire the call earlier, at the member's bound. Either way nothing is left waiting at the port.
            ///
            /// # Rules
            ///
            /// - response within 50000 us
            /// - require `level < 100`
            ///
            /// # Parameters
            ///
            /// - `level`: The level to hold.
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
            /// The average cabin temperature over a window of samples.
            ///
            ///Sends query `average` and waits for its outcome, as `block_on` over `Client::average`. At this client's timeout a call that was never sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, and one that was sent is `Transport::Timeout`, which this client answers because its timeout ended the wait; the port may expire the call earlier, at the member's bound. Either way nothing is left waiting at the port.
            ///
            /// # Rules
            ///
            /// - response within 200000 us
            /// - require `window > 0`
            /// - ensure `result >= 0`
            ///
            /// # Parameters
            ///
            /// - `window`
            ///   - range 0 ..= 100000
            ///
            /// Available since 1.1.
            pub fn average(
                &mut self,
                window: super::super::Window,
            ) -> ::core::result::Result<
                super::super::Average,
                ::ridl_rt::error::ClientError,
            > {
                let __deadline = __deadline_after(self.timeout);
                let mut __call = super::Client::average(&mut self.inner, window);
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
            super::super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Port = P;
            /// Binds the face to a port, with no timeout. The port is held by value: pass a handle, or a `&mut` borrow of one.
            ///
            /// # Panics
            ///
            /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::Client`'s `new`. A program that must not panic makes the same comparison first, `port.catalog() == <Cabin as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Cabin` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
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
            super::super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Interface = super::super::Cabin;
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::ConsumerFace for Client<P>
        where
            super::super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        {}
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Timeout for Client<P>
        where
            super::super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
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
            super::super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Next<'a> = ::core::result::Result<
                ::core::option::Option<super::Event>,
                ::ridl_rt::port::ReadError,
            >
            where
                Self: 'a;
            ///Waits for the next occurrence of any subscribed event of interface `Cabin` and returns it, routed to its variant by ordinal, or `Ok(None)` when this client's timeout passes first. With no timeout it returns only with an occurrence or a read failure. It is `block_on` over the async client's `ridl_rt::face::Events::next_event`.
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
            super::super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            /// A warning the controller raises.
            ///
            ///Starts delivery of event `warning`, as the async client's `Subscribe::subscribe_warning` does.
            ///
            /// # Rules
            ///
            /// - interval 100000 ..= 1000000 us
            fn subscribe_warning(
                &mut self,
            ) -> ::core::result::Result<(), ::ridl_rt::port::SubscribeError> {
                super::Subscribe::subscribe_warning(&mut self.inner)
            }
        }
        /// Serves interface `Cabin`'s commands and queries with `p`, over the handler port `h`, on the calling thread, until the handler port fails or `timeout` passes: it is `block_on` over `serve`. A failure is returned as `serve`'s future resolves to it; the timeout is `Ok(())`, so a loop that also does other work can call this repeatedly. With `None` it returns only on a failure. `h` is dropped when this returns.
        ///
        /// # Panics
        ///
        /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::serve`. A program that must not panic makes the same comparison first, `h.catalog() == <Cabin as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Cabin` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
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
            super::super::Cabin: ::ridl_rt::contract::Sizes<H::Encoding>,
            super::super::Temperature: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Warning: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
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
///The generated interaction face of interface `Horn`.
#[allow(clippy::module_inception)]
pub mod horn {
    #[track_caller]
    fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
        let expected = <super::Horn as ::ridl_rt::contract::Interface>::CATALOG;
        if *found != *expected {
            ::core::panic!(
                "the face of interface `Horn` was generated from catalog {:?}, but the port is attached to catalog {:?}",
                expected, found
            );
        }
    }
    ///The consumer face of interface `Horn`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, in scope through `prelude`.
    pub struct Client<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader> {
        port: P,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader> Client<P>
    where
        super::Horn: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        ///Reads signal `active` and returns its value with the provenance, the freshness and the envelope the runtime resolved. Before the first publication, and when the channel is invalidated with no prior publication, there is no payload to check and the value is the channel's init value, under `Provenance::Init` or `Provenance::Invalid(Cause::Declared)` respectively (ridl §4.4, §4.5). A payload that fails its check is reported as `Provenance::Invalid` with the detection; the runtime keeps the last good value, or the init value when there is none (`SignalReader::check_with`).
        ///
        /// # Rules
        ///
        /// - period 10000 us
        pub fn active(
            &self,
        ) -> ::core::result::Result<
            ::ridl_rt::sample::Sample<super::Health>,
            ::ridl_rt::port::ReadError,
        > {
            let mut __buf = <super::Health as ::ridl_rt::payload::Payload<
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
                        <super::HornActive as ::ridl_rt::contract::Signal>::init(),
                        raw.provenance,
                    )
                }
                _ => {
                    match ::ridl_rt::payload::Ref::<
                        super::Health,
                        P::Encoding,
                    >::verify(&buf[..raw.len]) {
                        Ok(checked) => (checked.decode(), raw.provenance),
                        Err(error) => {
                            (
                                <super::HornActive as ::ridl_rt::contract::Signal>::init(),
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
    }
    impl<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader> Client<P> {
        #[allow(dead_code)]
        pub(crate) fn __ridl_view(
            port: P,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) -> Self {
            Client { port, iface }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader,
    > ::ridl_rt::face::Bind for Client<P>
    where
        super::Horn: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Port = P;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Horn as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Horn` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: P) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            <super::Horn as __ridl_face::__RidlFace<
                P::Encoding,
            >>::register_checks(
                &port,
                <super::Horn as ::ridl_rt::contract::Interface>::NUMBER,
            );
            Client {
                port,
                iface: <super::Horn as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::Horn: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Interface = super::Horn;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::Horn: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {}
    ///Stages the invalid state of one signal of interface `Horn`: one method per signal, implemented by `Publisher`. A trait rather than inherent methods so that a member of the interface may be named `invalidate<Signal>`; `prelude` brings it into scope anonymously.
    pub trait Invalidate {
        ///Stages the invalid state for signal `active`, with `Cause::Declared`. It is published by `commit`.
        fn invalidate_active(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError>;
    }
    ///The provider face of interface `Horn`'s signals and events. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `commit` is `ridl_rt::face::Publish`'s and `invalidate_<signal>` is this module's `Invalidate`'s, all in scope through `prelude`.
    pub struct Publisher<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter> {
        port: W,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter> Publisher<W>
    where
        super::Horn: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        ///Stages a new value for signal `active`. It is published by `commit`.
        ///
        /// # Rules
        ///
        /// - period 10000 us
        pub fn active(
            &mut self,
            value: super::Health,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError> {
            let mut __buf = <super::Health as ::ridl_rt::payload::Payload<
                W::Encoding,
            >>::BUFFER;
            let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
                &mut __buf,
            );
            let bytes = match ::ridl_rt::payload::Ref::<
                super::Health,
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
                        "encoding `Health` needs {} bytes and the payload buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                        needed, available
                    )
                }
                Err(_) => unreachable!("encoding `Health` failed"),
            };
            self.port.set(self.iface, ::ridl_rt::contract::Ordinal(1u32), bytes)
        }
    }
    impl<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter> Publisher<W> {
        #[allow(dead_code)]
        pub(crate) fn __ridl_view(
            port: W,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) -> Self {
            Publisher { port, iface }
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter,
    > ::ridl_rt::face::Bind for Publisher<W>
    where
        super::Horn: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        type Port = W;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Horn as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Horn` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: W) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            Publisher {
                port,
                iface: <super::Horn as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter,
    > ::ridl_rt::face::Face for Publisher<W>
    where
        super::Horn: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        type Interface = super::Horn;
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter,
    > ::ridl_rt::face::ProviderFace for Publisher<W>
    where
        super::Horn: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<W::Encoding>,
    {}
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter,
    > ::ridl_rt::face::Publish for Publisher<W>
    where
        super::Horn: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        /// Publishes the staged signal changes: every change staged
        /// through this publisher and through each of its views when
        /// this is the publisher of its interface, and only the
        /// changes staged under this instance's interface number
        /// when this is the view of one instance.
        fn commit(&mut self) {
            if self.iface == <super::Horn as ::ridl_rt::contract::Interface>::NUMBER {
                self.port.commit()
            } else {
                self.port.commit_interface(self.iface)
            }
        }
    }
    impl<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter> Invalidate
    for Publisher<W>
    where
        super::Horn: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        fn invalidate_active(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError> {
            self.port.invalidate(self.iface, ::ridl_rt::contract::Ordinal(1u32))
        }
    }
    pub(crate) mod __ridl_face {
        pub trait __RidlFace<E: ::ridl_rt::encoding::Encoding> {
            fn register_checks<P: ::ridl_rt::port::SignalReader>(
                port: &P,
                iface: ::ridl_rt::contract::InterfaceNo,
            );
        }
    }
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Horn
    where
        super::Horn: ::ridl_rt::contract::Sizes<E>,
        super::Health: ::ridl_rt::payload::Payload<E>,
    {
        fn register_checks<P: ::ridl_rt::port::SignalReader>(
            port: &P,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) {
            ::ridl_rt::port::SignalReader::check_with(
                port,
                iface,
                ::ridl_rt::contract::Ordinal(1u32),
                ::ridl_rt::payload::check::<super::Health, E>,
            );
        }
    }
    ///The traits a consumer of interface `Horn`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `commit`, `invalidate_<signal>` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
        pub use ::ridl_rt::face::Publish;
        pub use super::Invalidate as _;
    }
}
///The generated interaction face of interface `Siren`.
#[allow(clippy::module_inception)]
pub mod siren {
    #[track_caller]
    fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
        let expected = <super::Siren as ::ridl_rt::contract::Interface>::CATALOG;
        if *found != *expected {
            ::core::panic!(
                "the face of interface `Siren` was generated from catalog {:?}, but the port is attached to catalog {:?}",
                expected, found
            );
        }
    }
    ///Starts delivery of one event of interface `Siren`: one method per event, implemented by `Client` and by `blocking::Client`. A trait rather than inherent methods so that a member of the interface may be named `subscribe<Event>`; `prelude` brings it into scope anonymously.
    pub trait Subscribe {
        ///Starts delivery of event `tripped`.
        fn subscribe_tripped(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::SubscribeError>;
    }
    ///The consumer face of interface `Siren`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `next_event` is `ridl_rt::face::Events`'s and `subscribe_<event>` is this module's `Subscribe`'s, all in scope through `prelude`.
    pub struct Client<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
            + ::ridl_rt::port::Wakeable,
    > {
        port: P,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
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
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Bind for Client<P>
    where
        super::Siren: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Port = P;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Siren as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Siren` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: P) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            Client {
                port,
                iface: <super::Siren as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::Siren: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Interface = super::Siren;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::Siren: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
    {}
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Events for Client<P>
    where
        super::Siren: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Next<'a> = NextEvent<'a, P> where Self: 'a;
        /// Takes the next occurrence of any subscribed event of interface `Siren`, routed to its variant by ordinal, as a future: it resolves when an occurrence is waiting and is `Pending` while none is. One method serves every event, because the payload type is not known until the occurrence's ordinal is read. The future holds this client's port until it is dropped.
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
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
            + ::ridl_rt::port::Wakeable,
    > Subscribe for Client<P>
    where
        super::Siren: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        ///Starts delivery of event `tripped`.
        ///
        /// # Rules
        ///
        /// - interval 100000 ..= 1000000 us
        fn subscribe_tripped(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::SubscribeError> {
            self.port.subscribe(self.iface, &[::ridl_rt::contract::Ordinal(1u32)])
        }
    }
    ///One occurrence of an event of interface `Siren`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Event {
        ///An occurrence of event `tripped`.
        Tripped(::ridl_rt::sample::Occurrence<super::Warning>),
    }
    ///The future of `ridl_rt::face::Events::next_event` on the `Client` of interface `Siren`. Each poll registers its interest in the interface's events, reads the queue once, and returns: an occurrence resolves it, and a read failure resolves it with that failure. It can be polled again after it resolved, for the next occurrence.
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
        super::Siren: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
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
        super::Siren: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let mut __buf = <super::Siren as ::ridl_rt::contract::Sizes<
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
        <super::Siren as __ridl_face::__RidlFace<
            P::Encoding,
        >>::decode_event(&occurrence, &buf[..occurrence.len])
            .map(Some)
    }
    ///The provider face of interface `Siren`'s signals and events. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, in scope through `prelude`.
    pub struct Publisher<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSink> {
        port: W,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSink> Publisher<W>
    where
        super::Siren: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        ///Raises one occurrence of event `tripped`.
        ///
        /// # Rules
        ///
        /// - interval 100000 ..= 1000000 us
        pub fn tripped(
            &mut self,
            value: super::Warning,
        ) -> ::core::result::Result<(), ::ridl_rt::port::RaiseError> {
            let mut __buf = <super::Warning as ::ridl_rt::payload::Payload<
                W::Encoding,
            >>::BUFFER;
            let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
                &mut __buf,
            );
            let bytes = match ::ridl_rt::payload::Ref::<
                super::Warning,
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
                        "encoding `Warning` needs {} bytes and the payload buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                        needed, available
                    )
                }
                Err(_) => unreachable!("encoding `Warning` failed"),
            };
            self.port
                .raise(
                    self.iface,
                    ::ridl_rt::contract::Ordinal(1u32),
                    bytes,
                    ::core::option::Option::None,
                )
        }
    }
    impl<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSink> Publisher<W> {
        #[allow(dead_code)]
        pub(crate) fn __ridl_view(
            port: W,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) -> Self {
            Publisher { port, iface }
        }
    }
    impl<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSink> ::ridl_rt::face::Bind
    for Publisher<W>
    where
        super::Siren: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        type Port = W;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Siren as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Siren` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: W) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            Publisher {
                port,
                iface: <super::Siren as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSink> ::ridl_rt::face::Face
    for Publisher<W>
    where
        super::Siren: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        type Interface = super::Siren;
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSink,
    > ::ridl_rt::face::ProviderFace for Publisher<W>
    where
        super::Siren: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<W::Encoding>,
    {}
    pub(crate) mod __ridl_face {
        pub trait __RidlFace<E: ::ridl_rt::encoding::Encoding> {
            fn decode_event(
                occurrence: &::ridl_rt::port::RawOccurrence,
                bytes: &[u8],
            ) -> ::core::result::Result<super::Event, ::ridl_rt::port::ReadError>;
        }
    }
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Siren
    where
        super::Siren: ::ridl_rt::contract::Sizes<E>,
        super::Warning: ::ridl_rt::payload::Payload<E>,
    {
        fn decode_event(
            occurrence: &::ridl_rt::port::RawOccurrence,
            bytes: &[u8],
        ) -> ::core::result::Result<Event, ::ridl_rt::port::ReadError> {
            match occurrence.ord {
                ::ridl_rt::contract::Ordinal(1u32) => {
                    Ok(
                        Event::Tripped(::ridl_rt::sample::Occurrence {
                            payload: match ::ridl_rt::payload::Ref::<
                                super::Warning,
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
    ///The traits a consumer of interface `Siren`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `next_event`, `subscribe_<event>`, `with_timeout`, `set_timeout` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
        pub use ::ridl_rt::face::Events;
        pub use super::Subscribe as _;
        #[cfg(feature = "std")]
        pub use ::ridl_rt::face::Timeout;
    }
    ///The blocking face of interface `Siren`, under the crate's `std` feature: `Client`, and `serve` when the interface declares a command or a query, as `ridl_rt::task::block_on` over the async face's futures, each bounded by a timeout. What a call does is the future's; this module adds the thread's wait and the timeout.
    #[cfg(feature = "std")]
    pub mod blocking {
        fn __deadline_after(
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::option::Option<::std::time::Instant> {
            timeout.and_then(|timeout| ::std::time::Instant::now().checked_add(timeout))
        }
        ///The blocking consumer face of interface `Siren`: the async `Client` with a timeout, over the same ports. Every call is `ridl_rt::task::block_on` over the async call's future, so a call parks the calling thread until its outcome or this client's timeout. The port measures the bound of a sent call and ends the call with the expired outcome when it decides that the call is lost; a runtime that also wakes the waiter then ends a blocking call with no client timeout. `ridl-loopback` expires a call only when it is read and wakes nobody when its clock is advanced, so over it a call that no provider serves returns only at this client's timeout. The timeout is `None` until `with_timeout` or `set_timeout` sets it, and with none a call returns only with its outcome, or with the expired outcome of a port that decides the call is lost and wakes the waiter. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `with_timeout` and `set_timeout` are `ridl_rt::face::Timeout`'s, `next_event` is `ridl_rt::face::Events`'s and `subscribe_<event>` is the parent module's `Subscribe`'s, all in scope through the parent module's `prelude`.
        pub struct Client<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
                + ::ridl_rt::port::Wakeable,
        > {
            inner: super::Client<P>,
            timeout: ::core::option::Option<::std::time::Duration>,
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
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
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Bind for Client<P>
        where
            super::super::Siren: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Port = P;
            /// Binds the face to a port, with no timeout. The port is held by value: pass a handle, or a `&mut` borrow of one.
            ///
            /// # Panics
            ///
            /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::Client`'s `new`. A program that must not panic makes the same comparison first, `port.catalog() == <Siren as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Siren` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
            #[track_caller]
            fn new(port: P) -> Self {
                Client {
                    inner: <super::Client<P> as ::ridl_rt::face::Bind>::new(port),
                    timeout: None,
                }
            }
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Face for Client<P>
        where
            super::super::Siren: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Interface = super::super::Siren;
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::ConsumerFace for Client<P>
        where
            super::super::Siren: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        {}
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Timeout for Client<P>
        where
            super::super::Siren: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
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
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Events for Client<P>
        where
            super::super::Siren: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Next<'a> = ::core::result::Result<
                ::core::option::Option<super::Event>,
                ::ridl_rt::port::ReadError,
            >
            where
                Self: 'a;
            ///Waits for the next occurrence of any subscribed event of interface `Siren` and returns it, routed to its variant by ordinal, or `Ok(None)` when this client's timeout passes first. With no timeout it returns only with an occurrence or a read failure. It is `block_on` over the async client's `ridl_rt::face::Events::next_event`.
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
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::EventSource
                + ::ridl_rt::port::Wakeable,
        > super::Subscribe for Client<P>
        where
            super::super::Siren: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            ///Starts delivery of event `tripped`, as the async client's `Subscribe::subscribe_tripped` does.
            ///
            /// # Rules
            ///
            /// - interval 100000 ..= 1000000 us
            fn subscribe_tripped(
                &mut self,
            ) -> ::core::result::Result<(), ::ridl_rt::port::SubscribeError> {
                super::Subscribe::subscribe_tripped(&mut self.inner)
            }
        }
    }
}
///The generated interaction face of interface `Valve`.
#[allow(clippy::module_inception)]
pub mod valve {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct OpenCorrelation(pub ::ridl_rt::port::Correlation);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct SetBothCorrelation(pub ::ridl_rt::port::Correlation);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct PressureCorrelation(pub ::ridl_rt::port::Correlation);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct StatusCorrelation(pub ::ridl_rt::port::Correlation);
    #[track_caller]
    fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
        let expected = <super::Valve as ::ridl_rt::contract::Interface>::CATALOG;
        if *found != *expected {
            ::core::panic!(
                "the face of interface `Valve` was generated from catalog {:?}, but the port is attached to catalog {:?}",
                expected, found
            );
        }
    }
    ///The consumer face of interface `Valve`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, in scope through `prelude`.
    pub struct Client<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: P,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > Client<P>
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        /// Sends command `open` and returns its future. The call is sent when this method runs, not when the future is first polled, and the future resolves on the outcome. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `level`
        ///   - range 0 ..= 100
        pub fn open(&mut self, level: super::Level) -> OpenCall<'_, P> {
            let __arg = level;
            let deadline = <super::ValveOpen as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.now().0.saturating_add(max.0),
                ));
            let phase = match send_open(&mut self.port, self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            &mut self.port,
                            correlation.0,
                            deadline,
                        );
                    }
                    OpenPhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => OpenPhase::Unsent(__arg),
                Err(error) => OpenPhase::Failed(error),
            };
            OpenCall {
                port: &mut self.port,
                iface: self.iface,
                phase,
                deadline,
            }
        }
        /// A call with two parameters: its argument type is induced.
        ///
        /// Sends command `setBoth` and returns its future. The call is sent when this method runs, not when the future is first polled, and the future resolves on the outcome. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `level`
        ///   - range 0 ..= 100
        /// - `window`
        ///   - range 0 ..= 100000
        pub fn set_both(
            &mut self,
            args: super::ValveSetBothParams,
        ) -> SetBothCall<'_, P> {
            let __arg = args;
            let deadline = <super::ValveSetBoth as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.now().0.saturating_add(max.0),
                ));
            let phase = match send_set_both(&mut self.port, self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            &mut self.port,
                            correlation.0,
                            deadline,
                        );
                    }
                    SetBothPhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => SetBothPhase::Unsent(__arg),
                Err(error) => SetBothPhase::Failed(error),
            };
            SetBothCall {
                port: &mut self.port,
                iface: self.iface,
                phase,
                deadline,
            }
        }
        /// Sends query `pressure` and returns its future. The call is sent when this method runs, not when the future is first polled, and the future resolves on the outcome. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 3000000 us
        ///
        /// # Parameters
        ///
        /// - `window`
        ///   - range 0 ..= 100000
        pub fn pressure(&mut self, window: super::Window) -> PressureCall<'_, P> {
            let __arg = window;
            let deadline = <super::ValvePressure as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.now().0.saturating_add(max.0),
                ));
            let phase = match send_pressure(&mut self.port, self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            &mut self.port,
                            correlation.0,
                            deadline,
                        );
                    }
                    PressurePhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => PressurePhase::Unsent(__arg),
                Err(error) => PressurePhase::Failed(error),
            };
            PressureCall {
                port: &mut self.port,
                iface: self.iface,
                phase,
                deadline,
            }
        }
        /// A call with none: its argument type is an induced struct with no field.
        ///
        /// Sends query `status` and returns its future. The call is sent when this method runs, not when the future is first polled, and the future resolves on the outcome. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 3000000 us
        pub fn status(&mut self, args: super::ValveStatusParams) -> StatusCall<'_, P> {
            let __arg = args;
            let deadline = <super::ValveStatus as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.now().0.saturating_add(max.0),
                ));
            let phase = match send_status(&mut self.port, self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            &mut self.port,
                            correlation.0,
                            deadline,
                        );
                    }
                    StatusPhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => StatusPhase::Unsent(__arg),
                Err(error) => StatusPhase::Failed(error),
            };
            StatusCall {
                port: &mut self.port,
                iface: self.iface,
                phase,
                deadline,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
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
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Bind for Client<P>
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Port = P;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Valve as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Valve` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: P) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            Client {
                port,
                iface: <super::Valve as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Interface = super::Valve;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {}
    ///The future of command `open`, returned by `Client::open`. It resolves to the delivery acknowledgment: `Ok(())`, or the outcome the provider settled; to `ClientError::Send` when the call was not sent, including `SendError::Busy` when no slot was free within the call's bound; and, once the call was sent, only to the outcome the port returns. The future hands the call's deadline to the port with `Caller::expire_at` when it sends, and the port decides when the call is lost and which expired outcome it then returns. Each poll registers its interest, reads the port once, and returns. Dropping the future while it waits for its outcome calls `Caller::forget` on the call; a future that has taken its outcome has already done so. Polling it again after it resolved panics.
    #[must_use = "the command was sent, or waits for a slot; its outcome is taken only when the future is polled"]
    pub struct OpenCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: OpenPhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum OpenPhase {
        Unsent(super::Level),
        Waiting(OpenCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > OpenCall<'_, P>
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn expired(&self) -> bool {
            self.deadline.is_some_and(|deadline| self.port.now() > deadline)
        }
        #[cfg(feature = "std")]
        fn sent(&self) -> bool {
            matches!(self.phase, OpenPhase::Waiting(_))
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for OpenCall<'_, P>
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<(), ::ridl_rt::error::ClientError>;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, OpenPhase::Done) {
                    OpenPhase::Done => panic!("`OpenCall` polled after completion"),
                    OpenPhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    OpenPhase::Unsent(__arg) => {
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
                        match send_open(&mut *this.port, this.iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = this.deadline {
                                    this.port.expire_at(correlation.0, deadline);
                                }
                                this.phase = OpenPhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = OpenPhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    OpenPhase::Waiting(correlation) => {
                        this.port
                            .wake_on(
                                ::ridl_rt::port::Interest::Outcome(correlation.0),
                                cx.waker(),
                            );
                        let outcome = match poll_open_ack(&mut *this.port, correlation) {
                            Some(outcome) => {
                                outcome.map_err(::ridl_rt::error::ClientError::Call)
                            }
                            None => {
                                this.phase = OpenPhase::Waiting(correlation);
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
    > ::core::ops::Drop for OpenCall<'_, P> {
        fn drop(&mut self) {
            if let OpenPhase::Waiting(correlation) = &self.phase {
                self.port.forget(correlation.0);
            }
        }
    }
    ///The future of command `setBoth`, returned by `Client::set_both`. It resolves to the delivery acknowledgment: `Ok(())`, or the outcome the provider settled; to `ClientError::Send` when the call was not sent, including `SendError::Busy` when no slot was free within the call's bound; and, once the call was sent, only to the outcome the port returns. The future hands the call's deadline to the port with `Caller::expire_at` when it sends, and the port decides when the call is lost and which expired outcome it then returns. Each poll registers its interest, reads the port once, and returns. Dropping the future while it waits for its outcome calls `Caller::forget` on the call; a future that has taken its outcome has already done so. Polling it again after it resolved panics.
    #[must_use = "the command was sent, or waits for a slot; its outcome is taken only when the future is polled"]
    pub struct SetBothCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: SetBothPhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum SetBothPhase {
        Unsent(super::ValveSetBothParams),
        Waiting(SetBothCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > SetBothCall<'_, P>
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn expired(&self) -> bool {
            self.deadline.is_some_and(|deadline| self.port.now() > deadline)
        }
        #[cfg(feature = "std")]
        fn sent(&self) -> bool {
            matches!(self.phase, SetBothPhase::Waiting(_))
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for SetBothCall<'_, P>
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<(), ::ridl_rt::error::ClientError>;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, SetBothPhase::Done) {
                    SetBothPhase::Done => panic!("`SetBothCall` polled after completion"),
                    SetBothPhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    SetBothPhase::Unsent(__arg) => {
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
                        match send_set_both(&mut *this.port, this.iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = this.deadline {
                                    this.port.expire_at(correlation.0, deadline);
                                }
                                this.phase = SetBothPhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = SetBothPhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    SetBothPhase::Waiting(correlation) => {
                        this.port
                            .wake_on(
                                ::ridl_rt::port::Interest::Outcome(correlation.0),
                                cx.waker(),
                            );
                        let outcome = match poll_set_both_ack(
                            &mut *this.port,
                            correlation,
                        ) {
                            Some(outcome) => {
                                outcome.map_err(::ridl_rt::error::ClientError::Call)
                            }
                            None => {
                                this.phase = SetBothPhase::Waiting(correlation);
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
    > ::core::ops::Drop for SetBothCall<'_, P> {
        fn drop(&mut self) {
            if let SetBothPhase::Waiting(correlation) = &self.phase {
                self.port.forget(correlation.0);
            }
        }
    }
    ///The future of query `pressure`, returned by `Client::pressure`. It resolves to the decoded reply, or the outcome the provider settled; to `ClientError::Send` when the call was not sent, including `SendError::Busy` when no slot was free within the call's bound; and, once the call was sent, only to the outcome the port returns. The future hands the call's deadline to the port with `Caller::expire_at` when it sends, and the port decides when the call is lost and which expired outcome it then returns. Each poll registers its interest, reads the port once, and returns. Dropping the future while it waits for its outcome calls `Caller::forget` on the call; a future that has taken its outcome has already done so. Polling it again after it resolved panics.
    #[must_use = "the query was sent, or waits for a slot; its outcome is taken only when the future is polled"]
    pub struct PressureCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: PressurePhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum PressurePhase {
        Unsent(super::Window),
        Waiting(PressureCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > PressureCall<'_, P>
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn expired(&self) -> bool {
            self.deadline.is_some_and(|deadline| self.port.now() > deadline)
        }
        #[cfg(feature = "std")]
        fn sent(&self) -> bool {
            matches!(self.phase, PressurePhase::Waiting(_))
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for PressureCall<'_, P>
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<
            super::Average,
            ::ridl_rt::error::ClientError,
        >;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, PressurePhase::Done) {
                    PressurePhase::Done => {
                        panic!("`PressureCall` polled after completion")
                    }
                    PressurePhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    PressurePhase::Unsent(__arg) => {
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
                        match send_pressure(&mut *this.port, this.iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = this.deadline {
                                    this.port.expire_at(correlation.0, deadline);
                                }
                                this.phase = PressurePhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = PressurePhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    PressurePhase::Waiting(correlation) => {
                        this.port
                            .wake_on(
                                ::ridl_rt::port::Interest::Outcome(correlation.0),
                                cx.waker(),
                            );
                        let outcome = match poll_pressure_reply(
                            &mut *this.port,
                            correlation,
                        ) {
                            Ok(Some(outcome)) => {
                                outcome.map_err(::ridl_rt::error::ClientError::Call)
                            }
                            Err(error) => Err(::ridl_rt::error::ClientError::Read(error)),
                            Ok(None) => {
                                this.phase = PressurePhase::Waiting(correlation);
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
    > ::core::ops::Drop for PressureCall<'_, P> {
        fn drop(&mut self) {
            if let PressurePhase::Waiting(correlation) = &self.phase {
                self.port.forget(correlation.0);
            }
        }
    }
    ///The future of query `status`, returned by `Client::status`. It resolves to the decoded reply, or the outcome the provider settled; to `ClientError::Send` when the call was not sent, including `SendError::Busy` when no slot was free within the call's bound; and, once the call was sent, only to the outcome the port returns. The future hands the call's deadline to the port with `Caller::expire_at` when it sends, and the port decides when the call is lost and which expired outcome it then returns. Each poll registers its interest, reads the port once, and returns. Dropping the future while it waits for its outcome calls `Caller::forget` on the call; a future that has taken its outcome has already done so. Polling it again after it resolved panics.
    #[must_use = "the query was sent, or waits for a slot; its outcome is taken only when the future is polled"]
    pub struct StatusCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: StatusPhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum StatusPhase {
        Unsent(super::ValveStatusParams),
        Waiting(StatusCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > StatusCall<'_, P>
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn expired(&self) -> bool {
            self.deadline.is_some_and(|deadline| self.port.now() > deadline)
        }
        #[cfg(feature = "std")]
        fn sent(&self) -> bool {
            matches!(self.phase, StatusPhase::Waiting(_))
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for StatusCall<'_, P>
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<
            super::Health,
            ::ridl_rt::error::ClientError,
        >;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, StatusPhase::Done) {
                    StatusPhase::Done => panic!("`StatusCall` polled after completion"),
                    StatusPhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    StatusPhase::Unsent(__arg) => {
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
                        match send_status(&mut *this.port, this.iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = this.deadline {
                                    this.port.expire_at(correlation.0, deadline);
                                }
                                this.phase = StatusPhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = StatusPhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    StatusPhase::Waiting(correlation) => {
                        this.port
                            .wake_on(
                                ::ridl_rt::port::Interest::Outcome(correlation.0),
                                cx.waker(),
                            );
                        let outcome = match poll_status_reply(
                            &mut *this.port,
                            correlation,
                        ) {
                            Ok(Some(outcome)) => {
                                outcome.map_err(::ridl_rt::error::ClientError::Call)
                            }
                            Err(error) => Err(::ridl_rt::error::ClientError::Read(error)),
                            Ok(None) => {
                                this.phase = StatusPhase::Waiting(correlation);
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
    > ::core::ops::Drop for StatusCall<'_, P> {
        fn drop(&mut self) {
            if let StatusPhase::Waiting(correlation) = &self.phase {
                self.port.forget(correlation.0);
            }
        }
    }
    pub(crate) fn send_open<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        level: &super::Level,
    ) -> ::core::result::Result<OpenCorrelation, ::ridl_rt::port::SendError>
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = level;
        <super::ValveOpen as ::ridl_rt::contract::Command>::require(__arg)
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
            .map(OpenCorrelation)
    }
    pub(crate) fn poll_open_ack<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        port: &mut P,
        correlation: OpenCorrelation,
    ) -> ::core::option::Option<::core::result::Result<(), ::ridl_rt::error::CallError>>
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        port.ack(correlation.0)
    }
    pub(crate) fn send_set_both<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        args: &super::ValveSetBothParams,
    ) -> ::core::result::Result<SetBothCorrelation, ::ridl_rt::port::SendError>
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = args;
        <super::ValveSetBoth as ::ridl_rt::contract::Command>::require(__arg)
            .map_err(|()| {
                ::ridl_rt::port::SendError::Contract(
                    ::ridl_rt::error::Contract::PreconditionFailed,
                )
            })?;
        let mut __buf = <super::ValveSetBothParams as ::ridl_rt::payload::Payload<
            P::Encoding,
        >>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let bytes = match ::ridl_rt::payload::Ref::<
            super::ValveSetBothParams,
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
                    "encoding `ValveSetBothParams` needs {} bytes and the argument buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                    needed, available
                )
            }
            Err(_) => unreachable!("encoding `ValveSetBothParams` failed"),
        };
        __port
            .command(
                __iface,
                ::ridl_rt::contract::Ordinal(3u32),
                bytes,
                ::core::option::Option::None,
            )
            .map(SetBothCorrelation)
    }
    pub(crate) fn poll_set_both_ack<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller,
    >(
        port: &mut P,
        correlation: SetBothCorrelation,
    ) -> ::core::option::Option<::core::result::Result<(), ::ridl_rt::error::CallError>>
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        port.ack(correlation.0)
    }
    pub(crate) fn send_pressure<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        window: &super::Window,
    ) -> ::core::result::Result<PressureCorrelation, ::ridl_rt::port::SendError>
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = window;
        <super::ValvePressure as ::ridl_rt::contract::Query>::require(__arg)
            .map_err(|()| {
                ::ridl_rt::port::SendError::Contract(
                    ::ridl_rt::error::Contract::PreconditionFailed,
                )
            })?;
        let mut __buf = <super::Window as ::ridl_rt::payload::Payload<
            P::Encoding,
        >>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let bytes = match ::ridl_rt::payload::Ref::<
            super::Window,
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
                    "encoding `Window` needs {} bytes and the argument buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                    needed, available
                )
            }
            Err(_) => unreachable!("encoding `Window` failed"),
        };
        __port
            .query(
                __iface,
                ::ridl_rt::contract::Ordinal(2u32),
                bytes,
                ::core::option::Option::None,
            )
            .map(PressureCorrelation)
    }
    pub(crate) fn poll_pressure_reply<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller,
    >(
        port: &mut P,
        correlation: PressureCorrelation,
    ) -> ::core::result::Result<
        ::core::option::Option<
            ::core::result::Result<super::Average, ::ridl_rt::error::CallError>,
        >,
        ::ridl_rt::port::ReadError,
    >
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let mut __buf = <super::Average as ::ridl_rt::payload::Payload<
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
                            super::Average,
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
    pub(crate) fn send_status<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        args: &super::ValveStatusParams,
    ) -> ::core::result::Result<StatusCorrelation, ::ridl_rt::port::SendError>
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = args;
        <super::ValveStatus as ::ridl_rt::contract::Query>::require(__arg)
            .map_err(|()| {
                ::ridl_rt::port::SendError::Contract(
                    ::ridl_rt::error::Contract::PreconditionFailed,
                )
            })?;
        let mut __buf = <super::ValveStatusParams as ::ridl_rt::payload::Payload<
            P::Encoding,
        >>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let bytes = match ::ridl_rt::payload::Ref::<
            super::ValveStatusParams,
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
                    "encoding `ValveStatusParams` needs {} bytes and the argument buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                    needed, available
                )
            }
            Err(_) => unreachable!("encoding `ValveStatusParams` failed"),
        };
        __port
            .query(
                __iface,
                ::ridl_rt::contract::Ordinal(4u32),
                bytes,
                ::core::option::Option::None,
            )
            .map(StatusCorrelation)
    }
    pub(crate) fn poll_status_reply<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller,
    >(
        port: &mut P,
        correlation: StatusCorrelation,
    ) -> ::core::result::Result<
        ::core::option::Option<
            ::core::result::Result<super::Health, ::ridl_rt::error::CallError>,
        >,
        ::ridl_rt::port::ReadError,
    >
    where
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let mut __buf = <super::Health as ::ridl_rt::payload::Payload<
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
                            super::Health,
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
    /// What an application implements to serve interface `Valve`'s calls.
    ///
    /// An argument is taken by reference because `serve` reads it again when it evaluates a query's `ensure` clauses.
    pub trait Provider {
        ///Serves command `open`. It returns nothing: a command has no failure the application reports (ridl §6.1). Arguments that break their typl constraints or the `require` clauses never reach it.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `level`
        ///   - range 0 ..= 100
        fn open(&mut self, level: &super::Level);
        /// A call with two parameters: its argument type is induced.
        ///
        ///Serves command `setBoth`. It returns nothing: a command has no failure the application reports (ridl §6.1). Arguments that break their typl constraints or the `require` clauses never reach it.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `level`
        ///   - range 0 ..= 100
        /// - `window`
        ///   - range 0 ..= 100000
        fn set_both(&mut self, args: &super::ValveSetBothParams);
        ///Serves query `pressure`. A reply that breaks an `ensure` clause is discarded by `serve`, which settles `ContractBroken` instead.
        ///
        /// # Rules
        ///
        /// - response within 3000000 us
        ///
        /// # Parameters
        ///
        /// - `window`
        ///   - range 0 ..= 100000
        fn pressure(&mut self, window: &super::Window) -> super::Average;
        /// A call with none: its argument type is an induced struct with no field.
        ///
        ///Serves query `status`. A reply that breaks an `ensure` clause is discarded by `serve`, which settles `ContractBroken` instead.
        ///
        /// # Rules
        ///
        /// - response within 3000000 us
        fn status(&mut self, args: &super::ValveStatusParams) -> super::Health;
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
        super::Valve: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        if buf.len()
            < <super::Valve as ::ridl_rt::contract::Sizes<H::Encoding>>::MAX_BUFFER_SIZE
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
                        != <super::Valve as ::ridl_rt::contract::Interface>::NUMBER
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
                        <super::Valve as __ridl_face::__RidlFace<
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
    /// Serves interface `Valve`'s commands and queries with `p`, over the handler port `h`, and returns the future that does the serving. `Handler::serve` is called with the interface's command and query ordinals when this function runs; a refusal is a future that is ready with `ProviderError::Serve`. Each poll of the future registers its interest in the interface's claims, then takes and settles the claims the handler has, at most 32 in one poll, so that one poll does not hold a single-threaded executor while callers keep sending. A poll that took 32 claims wakes the future's waker and is `Pending`, so the executor polls it again after other tasks have run; a poll that found no claim left before 32 is `Pending` without waking it. Under `ridl_rt::task::noop_waker` that wake is discarded, so a frame loop that polls the future once per frame settles at most 32 claims per frame; a frame loop that polls with `ridl_rt::task::flag_waker` polls again while its flag was set, up to the loop's own limit of polls per frame. The future resolves only when the handler port fails, to `ProviderError::Claim`; every claim settled before the failure stays settled. `h` is held by value and `p` by `&mut` until the future is dropped.
    ///
    /// # Panics
    ///
    /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before `Handler::serve` is called. A program that must not panic makes the same comparison first, `h.catalog() == <Valve as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Valve` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
    #[track_caller]
    pub fn serve<H, P>(mut h: H, p: &mut P) -> Serve<'_, H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
        super::Valve: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        check_catalog(::ridl_rt::port::Attached::catalog(&h));
        let state = match h
            .serve(
                <super::Valve as ::ridl_rt::contract::Interface>::NUMBER,
                &[
                    ::ridl_rt::contract::Ordinal(1u32),
                    ::ridl_rt::contract::Ordinal(3u32),
                    ::ridl_rt::contract::Ordinal(2u32),
                    ::ridl_rt::contract::Ordinal(4u32),
                ],
            )
        {
            Ok(()) => ServeState::Serving,
            Err(error) => ServeState::Refused(error),
        };
        Serve {
            handler: h,
            provider: p,
            buf: <super::Valve as ::ridl_rt::contract::Sizes<H::Encoding>>::CLAIM_BUFFER,
            state,
        }
    }
    ///The future `serve` returns over interface `Valve`. It holds the handler, the provider, and the claim buffer of `<Valve as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the encoding the handler port carries. It never resolves to `Ok`, and polling it again after it resolved panics.
    #[must_use = "claims are served only while the future is polled"]
    pub struct Serve<
        'a,
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    >
    where
        super::Valve: ::ridl_rt::contract::Sizes<H::Encoding>,
    {
        handler: H,
        provider: &'a mut P,
        buf: <super::Valve as ::ridl_rt::contract::Sizes<H::Encoding>>::ClaimBuffer,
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
        super::Valve: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<H::Encoding>,
    {}
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    > ::core::future::Future for Serve<'_, H, P>
    where
        super::Valve: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Health: ::ridl_rt::payload::Payload<H::Encoding>,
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
                                <super::Valve as ::ridl_rt::contract::Interface>::NUMBER,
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
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Valve
    where
        super::Valve: ::ridl_rt::contract::Sizes<E>,
        super::Level: ::ridl_rt::payload::Payload<E>,
        super::ValveSetBothParams: ::ridl_rt::payload::Payload<E>,
        super::Window: ::ridl_rt::payload::Payload<E>,
        super::Average: ::ridl_rt::payload::Payload<E>,
        super::ValveStatusParams: ::ridl_rt::payload::Payload<E>,
        super::Health: ::ridl_rt::payload::Payload<E>,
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
                            match <super::ValveOpen as ::ridl_rt::contract::Command>::require(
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
                                    Provider::open(&mut *p, &__arg);
                                    accepted
                                }
                            }
                        }
                    }
                }
                ::ridl_rt::contract::Ordinal(3u32) => {
                    let decoded = match ::ridl_rt::payload::Ref::<
                        super::ValveSetBothParams,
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
                            match <super::ValveSetBoth as ::ridl_rt::contract::Command>::require(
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
                                    Provider::set_both(&mut *p, &__arg);
                                    accepted
                                }
                            }
                        }
                    }
                }
                ::ridl_rt::contract::Ordinal(2u32) => {
                    let decoded = match ::ridl_rt::payload::Ref::<
                        super::Window,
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
                            match <super::ValvePressure as ::ridl_rt::contract::Query>::require(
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
                                    let reply = Provider::pressure(&mut *p, &__arg);
                                    match <super::ValvePressure as ::ridl_rt::contract::Query>::ensure(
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
                                                super::Average,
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
                                                        "encoding `Average` needs {} bytes and the dispatch buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                                                        needed, available
                                                    )
                                                }
                                                Err(_) => unreachable!("encoding `Average` failed"),
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                ::ridl_rt::contract::Ordinal(4u32) => {
                    let decoded = match ::ridl_rt::payload::Ref::<
                        super::ValveStatusParams,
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
                            match <super::ValveStatus as ::ridl_rt::contract::Query>::require(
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
                                    let reply = Provider::status(&mut *p, &__arg);
                                    match <super::ValveStatus as ::ridl_rt::contract::Query>::ensure(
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
                                                super::Health,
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
                                                        "encoding `Health` needs {} bytes and the dispatch buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                                                        needed, available
                                                    )
                                                }
                                                Err(_) => unreachable!("encoding `Health` failed"),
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
    ///The traits a consumer of interface `Valve`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `with_timeout`, `set_timeout` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
        #[cfg(feature = "std")]
        pub use ::ridl_rt::face::Timeout;
    }
    ///The blocking face of interface `Valve`, under the crate's `std` feature: `Client`, and `serve` when the interface declares a command or a query, as `ridl_rt::task::block_on` over the async face's futures, each bounded by a timeout. What a call does is the future's; this module adds the thread's wait and the timeout.
    #[cfg(feature = "std")]
    pub mod blocking {
        fn __deadline_after(
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::option::Option<::std::time::Instant> {
            timeout.and_then(|timeout| ::std::time::Instant::now().checked_add(timeout))
        }
        ///The blocking consumer face of interface `Valve`: the async `Client` with a timeout, over the same ports. Every call is `ridl_rt::task::block_on` over the async call's future, so a call parks the calling thread until its outcome or this client's timeout. The port measures the bound of a sent call and ends the call with the expired outcome when it decides that the call is lost; a runtime that also wakes the waiter then ends a blocking call with no client timeout. `ridl-loopback` expires a call only when it is read and wakes nobody when its clock is advanced, so over it a call that no provider serves returns only at this client's timeout. The timeout is `None` until `with_timeout` or `set_timeout` sets it, and with none a call returns only with its outcome, or with the expired outcome of a port that decides the call is lost and wakes the waiter. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `with_timeout` and `set_timeout` are `ridl_rt::face::Timeout`'s, all in scope through the parent module's `prelude`.
        pub struct Client<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > {
            inner: super::Client<P>,
            timeout: ::core::option::Option<::std::time::Duration>,
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > Client<P>
        where
            super::super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            ///Sends command `open` and waits for its outcome, as `block_on` over `Client::open`. At this client's timeout a call that was never sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, and one that was sent is `Transport::Undelivered`, which this client answers because its timeout ended the wait; the port may expire the call earlier, at the member's bound. Either way nothing is left waiting at the port.
            ///
            /// # Rules
            ///
            /// - response within 1000000 us
            ///
            /// # Parameters
            ///
            /// - `level`
            ///   - range 0 ..= 100
            pub fn open(
                &mut self,
                level: super::super::Level,
            ) -> ::core::result::Result<(), ::ridl_rt::error::ClientError> {
                let __deadline = __deadline_after(self.timeout);
                let mut __call = super::Client::open(&mut self.inner, level);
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
            /// A call with two parameters: its argument type is induced.
            ///
            ///Sends command `setBoth` and waits for its outcome, as `block_on` over `Client::set_both`. At this client's timeout a call that was never sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, and one that was sent is `Transport::Undelivered`, which this client answers because its timeout ended the wait; the port may expire the call earlier, at the member's bound. Either way nothing is left waiting at the port.
            ///
            /// # Rules
            ///
            /// - response within 1000000 us
            ///
            /// # Parameters
            ///
            /// - `level`
            ///   - range 0 ..= 100
            /// - `window`
            ///   - range 0 ..= 100000
            pub fn set_both(
                &mut self,
                args: super::super::ValveSetBothParams,
            ) -> ::core::result::Result<(), ::ridl_rt::error::ClientError> {
                let __deadline = __deadline_after(self.timeout);
                let mut __call = super::Client::set_both(&mut self.inner, args);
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
            ///Sends query `pressure` and waits for its outcome, as `block_on` over `Client::pressure`. At this client's timeout a call that was never sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, and one that was sent is `Transport::Timeout`, which this client answers because its timeout ended the wait; the port may expire the call earlier, at the member's bound. Either way nothing is left waiting at the port.
            ///
            /// # Rules
            ///
            /// - response within 3000000 us
            ///
            /// # Parameters
            ///
            /// - `window`
            ///   - range 0 ..= 100000
            pub fn pressure(
                &mut self,
                window: super::super::Window,
            ) -> ::core::result::Result<
                super::super::Average,
                ::ridl_rt::error::ClientError,
            > {
                let __deadline = __deadline_after(self.timeout);
                let mut __call = super::Client::pressure(&mut self.inner, window);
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
            /// A call with none: its argument type is an induced struct with no field.
            ///
            ///Sends query `status` and waits for its outcome, as `block_on` over `Client::status`. At this client's timeout a call that was never sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, and one that was sent is `Transport::Timeout`, which this client answers because its timeout ended the wait; the port may expire the call earlier, at the member's bound. Either way nothing is left waiting at the port.
            ///
            /// # Rules
            ///
            /// - response within 3000000 us
            pub fn status(
                &mut self,
                args: super::super::ValveStatusParams,
            ) -> ::core::result::Result<
                super::super::Health,
                ::ridl_rt::error::ClientError,
            > {
                let __deadline = __deadline_after(self.timeout);
                let mut __call = super::Client::status(&mut self.inner, args);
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
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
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
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Bind for Client<P>
        where
            super::super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Port = P;
            /// Binds the face to a port, with no timeout. The port is held by value: pass a handle, or a `&mut` borrow of one.
            ///
            /// # Panics
            ///
            /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::Client`'s `new`. A program that must not panic makes the same comparison first, `port.catalog() == <Valve as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Valve` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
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
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Face for Client<P>
        where
            super::super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Interface = super::super::Valve;
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::ConsumerFace for Client<P>
        where
            super::super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
        {}
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Timeout for Client<P>
        where
            super::super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::ValveSetBothParams: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::ValveStatusParams: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Health: ::ridl_rt::payload::Payload<P::Encoding>,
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
        /// Serves interface `Valve`'s commands and queries with `p`, over the handler port `h`, on the calling thread, until the handler port fails or `timeout` passes: it is `block_on` over `serve`. A failure is returned as `serve`'s future resolves to it; the timeout is `Ok(())`, so a loop that also does other work can call this repeatedly. With `None` it returns only on a failure. `h` is dropped when this returns.
        ///
        /// # Panics
        ///
        /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::serve`. A program that must not panic makes the same comparison first, `h.catalog() == <Valve as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Valve` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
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
            super::super::Valve: ::ridl_rt::contract::Sizes<H::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::ValveSetBothParams: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::ValveStatusParams: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Health: ::ridl_rt::payload::Payload<H::Encoding>,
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
///The generated interaction face of interface `Wiper`.
#[allow(clippy::module_inception)]
pub mod wiper {
    #[track_caller]
    fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
        let expected = <super::Wiper as ::ridl_rt::contract::Interface>::CATALOG;
        if *found != *expected {
            ::core::panic!(
                "the face of interface `Wiper` was generated from catalog {:?}, but the port is attached to catalog {:?}",
                expected, found
            );
        }
    }
    ///The consumer face of interface `Wiper`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, in scope through `prelude`.
    pub struct Client<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader> {
        port: P,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader> Client<P>
    where
        super::Wiper: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        ///Reads signal `speed` and returns its value with the provenance, the freshness and the envelope the runtime resolved. Before the first publication, and when the channel is invalidated with no prior publication, there is no payload to check and the value is the channel's init value, under `Provenance::Init` or `Provenance::Invalid(Cause::Declared)` respectively (ridl §4.4, §4.5). A payload that fails its check is reported as `Provenance::Invalid` with the detection; the runtime keeps the last good value, or the init value when there is none (`SignalReader::check_with`).
        ///
        /// # Rules
        ///
        /// - period 10000 us
        pub fn speed(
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
                .read(self.iface, ::ridl_rt::contract::Ordinal(2u32), buf)?;
            let (value, provenance) = match raw.provenance {
                ::ridl_rt::sample::Provenance::Init
                | ::ridl_rt::sample::Provenance::Invalid(_) if raw.len == 0 => {
                    (
                        <super::WiperSpeed as ::ridl_rt::contract::Signal>::init(),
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
                                <super::WiperSpeed as ::ridl_rt::contract::Signal>::init(),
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
    }
    impl<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader> Client<P> {
        #[allow(dead_code)]
        pub(crate) fn __ridl_view(
            port: P,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) -> Self {
            Client { port, iface }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader,
    > ::ridl_rt::face::Bind for Client<P>
    where
        super::Wiper: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Port = P;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Wiper as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Wiper` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: P) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            <super::Wiper as __ridl_face::__RidlFace<
                P::Encoding,
            >>::register_checks(
                &port,
                <super::Wiper as ::ridl_rt::contract::Interface>::NUMBER,
            );
            Client {
                port,
                iface: <super::Wiper as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::Wiper: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Interface = super::Wiper;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::Wiper: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
    {}
    ///Stages the invalid state of one signal of interface `Wiper`: one method per signal, implemented by `Publisher`. A trait rather than inherent methods so that a member of the interface may be named `invalidate<Signal>`; `prelude` brings it into scope anonymously.
    pub trait Invalidate {
        ///Stages the invalid state for signal `speed`, with `Cause::Declared`. It is published by `commit`.
        fn invalidate_speed(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError>;
    }
    ///The provider face of interface `Wiper`'s signals and events. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `commit` is `ridl_rt::face::Publish`'s and `invalidate_<signal>` is this module's `Invalidate`'s, all in scope through `prelude`.
    pub struct Publisher<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter> {
        port: W,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter> Publisher<W>
    where
        super::Wiper: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        ///Stages a new value for signal `speed`. It is published by `commit`.
        ///
        /// # Rules
        ///
        /// - period 10000 us
        pub fn speed(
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
            self.port.set(self.iface, ::ridl_rt::contract::Ordinal(2u32), bytes)
        }
    }
    impl<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter> Publisher<W> {
        #[allow(dead_code)]
        pub(crate) fn __ridl_view(
            port: W,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) -> Self {
            Publisher { port, iface }
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter,
    > ::ridl_rt::face::Bind for Publisher<W>
    where
        super::Wiper: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        type Port = W;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Wiper as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Wiper` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: W) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            Publisher {
                port,
                iface: <super::Wiper as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter,
    > ::ridl_rt::face::Face for Publisher<W>
    where
        super::Wiper: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        type Interface = super::Wiper;
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter,
    > ::ridl_rt::face::ProviderFace for Publisher<W>
    where
        super::Wiper: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {}
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter,
    > ::ridl_rt::face::Publish for Publisher<W>
    where
        super::Wiper: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        /// Publishes the staged signal changes: every change staged
        /// through this publisher and through each of its views when
        /// this is the publisher of its interface, and only the
        /// changes staged under this instance's interface number
        /// when this is the view of one instance.
        fn commit(&mut self) {
            if self.iface == <super::Wiper as ::ridl_rt::contract::Interface>::NUMBER {
                self.port.commit()
            } else {
                self.port.commit_interface(self.iface)
            }
        }
    }
    impl<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter> Invalidate
    for Publisher<W>
    where
        super::Wiper: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        fn invalidate_speed(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError> {
            self.port.invalidate(self.iface, ::ridl_rt::contract::Ordinal(2u32))
        }
    }
    pub(crate) mod __ridl_face {
        pub trait __RidlFace<E: ::ridl_rt::encoding::Encoding> {
            fn register_checks<P: ::ridl_rt::port::SignalReader>(
                port: &P,
                iface: ::ridl_rt::contract::InterfaceNo,
            );
        }
    }
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Wiper
    where
        super::Wiper: ::ridl_rt::contract::Sizes<E>,
        super::Level: ::ridl_rt::payload::Payload<E>,
    {
        fn register_checks<P: ::ridl_rt::port::SignalReader>(
            port: &P,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) {
            ::ridl_rt::port::SignalReader::check_with(
                port,
                iface,
                ::ridl_rt::contract::Ordinal(2u32),
                ::ridl_rt::payload::check::<super::Level, E>,
            );
        }
    }
    ///The traits a consumer of interface `Wiper`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `commit`, `invalidate_<signal>` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
        pub use ::ridl_rt::face::Publish;
        pub use super::Invalidate as _;
    }
}
///The generated interaction face of interface `Zone`.
#[allow(clippy::module_inception)]
pub mod zone {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct SetLevelCorrelation(pub ::ridl_rt::port::Correlation);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct AverageCorrelation(pub ::ridl_rt::port::Correlation);
    #[track_caller]
    fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
        let expected = <super::Zone as ::ridl_rt::contract::Interface>::CATALOG;
        if *found != *expected {
            ::core::panic!(
                "the face of interface `Zone` was generated from catalog {:?}, but the port is attached to catalog {:?}",
                expected, found
            );
        }
    }
    ///The consumer face of interface `Zone`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, in scope through `prelude`.
    pub struct Client<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: P,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > Client<P>
    where
        super::Zone: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        /// The zone level.
        ///
        ///Reads signal `level` and returns its value with the provenance, the freshness and the envelope the runtime resolved. Before the first publication, and when the channel is invalidated with no prior publication, there is no payload to check and the value is the channel's init value, under `Provenance::Init` or `Provenance::Invalid(Cause::Declared)` respectively (ridl §4.4, §4.5). A payload that fails its check is reported as `Provenance::Invalid` with the detection; the runtime keeps the last good value, or the init value when there is none (`SignalReader::check_with`).
        ///
        /// # Rules
        ///
        /// - period 10000 us
        #[deprecated(note = "use Cabin.temperature")]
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
                        <super::ZoneLevel as ::ridl_rt::contract::Signal>::init(),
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
                                <super::ZoneLevel as ::ridl_rt::contract::Signal>::init(),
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
        /// Sets the zone level.
        ///
        /// Sends command `setLevel` and returns its future. The call is sent when this method runs, not when the future is first polled, and the future resolves on the outcome. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `level`
        ///   - range 0 ..= 100
        #[deprecated(note = "use Cabin.setLevel")]
        pub fn set_level(&mut self, level: super::Level) -> SetLevelCall<'_, P> {
            let __arg = level;
            let deadline = <super::ZoneSetLevel as ::ridl_rt::contract::Interaction>::MEMBER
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
        /// The average zone level over a window of samples.
        ///
        /// Sends query `average` and returns its future. The call is sent when this method runs, not when the future is first polled, and the future resolves on the outcome. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 3000000 us
        ///
        /// # Parameters
        ///
        /// - `window`
        ///   - range 0 ..= 100000
        #[deprecated(note = "use Cabin.average")]
        pub fn average(&mut self, window: super::Window) -> AverageCall<'_, P> {
            let __arg = window;
            let deadline = <super::ZoneAverage as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.now().0.saturating_add(max.0),
                ));
            let phase = match send_average(&mut self.port, self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            &mut self.port,
                            correlation.0,
                            deadline,
                        );
                    }
                    AveragePhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => AveragePhase::Unsent(__arg),
                Err(error) => AveragePhase::Failed(error),
            };
            AverageCall {
                port: &mut self.port,
                iface: self.iface,
                phase,
                deadline,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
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
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Bind for Client<P>
    where
        super::Zone: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Port = P;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Zone as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Zone` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: P) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            <super::Zone as __ridl_face::__RidlFace<
                P::Encoding,
            >>::register_checks(
                &port,
                <super::Zone as ::ridl_rt::contract::Interface>::NUMBER,
            );
            Client {
                port,
                iface: <super::Zone as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::Zone: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Interface = super::Zone;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::Zone: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {}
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
        super::Zone: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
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
        super::Zone: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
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
    ///The future of query `average`, returned by `Client::average`. It resolves to the decoded reply, or the outcome the provider settled; to `ClientError::Send` when the call was not sent, including `SendError::Busy` when no slot was free within the call's bound; and, once the call was sent, only to the outcome the port returns. The future hands the call's deadline to the port with `Caller::expire_at` when it sends, and the port decides when the call is lost and which expired outcome it then returns. Each poll registers its interest, reads the port once, and returns. Dropping the future while it waits for its outcome calls `Caller::forget` on the call; a future that has taken its outcome has already done so. Polling it again after it resolved panics.
    #[must_use = "the query was sent, or waits for a slot; its outcome is taken only when the future is polled"]
    pub struct AverageCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: AveragePhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum AveragePhase {
        Unsent(super::Window),
        Waiting(AverageCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > AverageCall<'_, P>
    where
        super::Zone: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn expired(&self) -> bool {
            self.deadline.is_some_and(|deadline| self.port.now() > deadline)
        }
        #[cfg(feature = "std")]
        fn sent(&self) -> bool {
            matches!(self.phase, AveragePhase::Waiting(_))
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for AverageCall<'_, P>
    where
        super::Zone: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<
            super::Average,
            ::ridl_rt::error::ClientError,
        >;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, AveragePhase::Done) {
                    AveragePhase::Done => panic!("`AverageCall` polled after completion"),
                    AveragePhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    AveragePhase::Unsent(__arg) => {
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
                        match send_average(&mut *this.port, this.iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = this.deadline {
                                    this.port.expire_at(correlation.0, deadline);
                                }
                                this.phase = AveragePhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = AveragePhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    AveragePhase::Waiting(correlation) => {
                        this.port
                            .wake_on(
                                ::ridl_rt::port::Interest::Outcome(correlation.0),
                                cx.waker(),
                            );
                        let outcome = match poll_average_reply(
                            &mut *this.port,
                            correlation,
                        ) {
                            Ok(Some(outcome)) => {
                                outcome.map_err(::ridl_rt::error::ClientError::Call)
                            }
                            Err(error) => Err(::ridl_rt::error::ClientError::Read(error)),
                            Ok(None) => {
                                this.phase = AveragePhase::Waiting(correlation);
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
    > ::core::ops::Drop for AverageCall<'_, P> {
        fn drop(&mut self) {
            if let AveragePhase::Waiting(correlation) = &self.phase {
                self.port.forget(correlation.0);
            }
        }
    }
    pub(crate) fn send_set_level<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        level: &super::Level,
    ) -> ::core::result::Result<SetLevelCorrelation, ::ridl_rt::port::SendError>
    where
        super::Zone: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = level;
        <super::ZoneSetLevel as ::ridl_rt::contract::Command>::require(__arg)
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
                ::ridl_rt::contract::Ordinal(2u32),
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
        super::Zone: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        port.ack(correlation.0)
    }
    pub(crate) fn send_average<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        window: &super::Window,
    ) -> ::core::result::Result<AverageCorrelation, ::ridl_rt::port::SendError>
    where
        super::Zone: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = window;
        <super::ZoneAverage as ::ridl_rt::contract::Query>::require(__arg)
            .map_err(|()| {
                ::ridl_rt::port::SendError::Contract(
                    ::ridl_rt::error::Contract::PreconditionFailed,
                )
            })?;
        let mut __buf = <super::Window as ::ridl_rt::payload::Payload<
            P::Encoding,
        >>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let bytes = match ::ridl_rt::payload::Ref::<
            super::Window,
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
                    "encoding `Window` needs {} bytes and the argument buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                    needed, available
                )
            }
            Err(_) => unreachable!("encoding `Window` failed"),
        };
        __port
            .query(
                __iface,
                ::ridl_rt::contract::Ordinal(3u32),
                bytes,
                ::core::option::Option::None,
            )
            .map(AverageCorrelation)
    }
    pub(crate) fn poll_average_reply<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller,
    >(
        port: &mut P,
        correlation: AverageCorrelation,
    ) -> ::core::result::Result<
        ::core::option::Option<
            ::core::result::Result<super::Average, ::ridl_rt::error::CallError>,
        >,
        ::ridl_rt::port::ReadError,
    >
    where
        super::Zone: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let mut __buf = <super::Average as ::ridl_rt::payload::Payload<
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
                            super::Average,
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
    ///Stages the invalid state of one signal of interface `Zone`: one method per signal, implemented by `Publisher`. A trait rather than inherent methods so that a member of the interface may be named `invalidate<Signal>`; `prelude` brings it into scope anonymously.
    pub trait Invalidate {
        ///Stages the invalid state for signal `level`, with `Cause::Declared`. It is published by `commit`.
        fn invalidate_level(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError>;
    }
    ///The provider face of interface `Zone`'s signals and events. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `commit` is `ridl_rt::face::Publish`'s and `invalidate_<signal>` is this module's `Invalidate`'s, all in scope through `prelude`.
    pub struct Publisher<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter> {
        port: W,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter> Publisher<W>
    where
        super::Zone: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        /// The zone level.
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
    }
    impl<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter> Publisher<W> {
        #[allow(dead_code)]
        pub(crate) fn __ridl_view(
            port: W,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) -> Self {
            Publisher { port, iface }
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter,
    > ::ridl_rt::face::Bind for Publisher<W>
    where
        super::Zone: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        type Port = W;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <Zone as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Zone` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: W) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            Publisher {
                port,
                iface: <super::Zone as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter,
    > ::ridl_rt::face::Face for Publisher<W>
    where
        super::Zone: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        type Interface = super::Zone;
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter,
    > ::ridl_rt::face::ProviderFace for Publisher<W>
    where
        super::Zone: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<W::Encoding>,
    {}
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter,
    > ::ridl_rt::face::Publish for Publisher<W>
    where
        super::Zone: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        /// Publishes the staged signal changes: every change staged
        /// through this publisher and through each of its views when
        /// this is the publisher of its interface, and only the
        /// changes staged under this instance's interface number
        /// when this is the view of one instance.
        fn commit(&mut self) {
            if self.iface == <super::Zone as ::ridl_rt::contract::Interface>::NUMBER {
                self.port.commit()
            } else {
                self.port.commit_interface(self.iface)
            }
        }
    }
    impl<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter> Invalidate
    for Publisher<W>
    where
        super::Zone: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        fn invalidate_level(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError> {
            self.port.invalidate(self.iface, ::ridl_rt::contract::Ordinal(1u32))
        }
    }
    /// What an application implements to serve interface `Zone`'s calls.
    ///
    /// An argument is taken by reference because `serve` reads it again when it evaluates a query's `ensure` clauses.
    pub trait Provider {
        /// Sets the zone level.
        ///
        ///Serves command `setLevel`. It returns nothing: a command has no failure the application reports (ridl §6.1). Arguments that break their typl constraints or the `require` clauses never reach it.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `level`
        ///   - range 0 ..= 100
        #[deprecated(note = "use Cabin.setLevel")]
        fn set_level(&mut self, level: &super::Level);
        /// The average zone level over a window of samples.
        ///
        ///Serves query `average`. A reply that breaks an `ensure` clause is discarded by `serve`, which settles `ContractBroken` instead.
        ///
        /// # Rules
        ///
        /// - response within 3000000 us
        ///
        /// # Parameters
        ///
        /// - `window`
        ///   - range 0 ..= 100000
        #[deprecated(note = "use Cabin.average")]
        fn average(&mut self, window: &super::Window) -> super::Average;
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
        super::Zone: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        if buf.len()
            < <super::Zone as ::ridl_rt::contract::Sizes<H::Encoding>>::MAX_BUFFER_SIZE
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
                        != <super::Zone as ::ridl_rt::contract::Interface>::NUMBER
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
                        <super::Zone as __ridl_face::__RidlFace<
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
    /// Serves interface `Zone`'s commands and queries with `p`, over the handler port `h`, and returns the future that does the serving. `Handler::serve` is called with the interface's command and query ordinals when this function runs; a refusal is a future that is ready with `ProviderError::Serve`. Each poll of the future registers its interest in the interface's claims, then takes and settles the claims the handler has, at most 32 in one poll, so that one poll does not hold a single-threaded executor while callers keep sending. A poll that took 32 claims wakes the future's waker and is `Pending`, so the executor polls it again after other tasks have run; a poll that found no claim left before 32 is `Pending` without waking it. Under `ridl_rt::task::noop_waker` that wake is discarded, so a frame loop that polls the future once per frame settles at most 32 claims per frame; a frame loop that polls with `ridl_rt::task::flag_waker` polls again while its flag was set, up to the loop's own limit of polls per frame. The future resolves only when the handler port fails, to `ProviderError::Claim`; every claim settled before the failure stays settled. `h` is held by value and `p` by `&mut` until the future is dropped.
    ///
    /// # Panics
    ///
    /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before `Handler::serve` is called. A program that must not panic makes the same comparison first, `h.catalog() == <Zone as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Zone` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
    #[track_caller]
    pub fn serve<H, P>(mut h: H, p: &mut P) -> Serve<'_, H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
        super::Zone: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        check_catalog(::ridl_rt::port::Attached::catalog(&h));
        let state = match h
            .serve(
                <super::Zone as ::ridl_rt::contract::Interface>::NUMBER,
                &[::ridl_rt::contract::Ordinal(2u32), ::ridl_rt::contract::Ordinal(3u32)],
            )
        {
            Ok(()) => ServeState::Serving,
            Err(error) => ServeState::Refused(error),
        };
        Serve {
            handler: h,
            provider: p,
            buf: <super::Zone as ::ridl_rt::contract::Sizes<H::Encoding>>::CLAIM_BUFFER,
            state,
        }
    }
    ///The future `serve` returns over interface `Zone`. It holds the handler, the provider, and the claim buffer of `<Zone as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the encoding the handler port carries. It never resolves to `Ok`, and polling it again after it resolved panics.
    #[must_use = "claims are served only while the future is polled"]
    pub struct Serve<
        'a,
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    >
    where
        super::Zone: ::ridl_rt::contract::Sizes<H::Encoding>,
    {
        handler: H,
        provider: &'a mut P,
        buf: <super::Zone as ::ridl_rt::contract::Sizes<H::Encoding>>::ClaimBuffer,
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
        super::Zone: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
    {}
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    > ::core::future::Future for Serve<'_, H, P>
    where
        super::Zone: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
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
                                <super::Zone as ::ridl_rt::contract::Interface>::NUMBER,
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
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Zone
    where
        super::Zone: ::ridl_rt::contract::Sizes<E>,
        super::Level: ::ridl_rt::payload::Payload<E>,
        super::Window: ::ridl_rt::payload::Payload<E>,
        super::Average: ::ridl_rt::payload::Payload<E>,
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
        #[allow(deprecated)]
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
                            match <super::ZoneSetLevel as ::ridl_rt::contract::Command>::require(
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
                ::ridl_rt::contract::Ordinal(3u32) => {
                    let decoded = match ::ridl_rt::payload::Ref::<
                        super::Window,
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
                            match <super::ZoneAverage as ::ridl_rt::contract::Query>::require(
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
                                    let reply = Provider::average(&mut *p, &__arg);
                                    match <super::ZoneAverage as ::ridl_rt::contract::Query>::ensure(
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
                                                super::Average,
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
                                                        "encoding `Average` needs {} bytes and the dispatch buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                                                        needed, available
                                                    )
                                                }
                                                Err(_) => unreachable!("encoding `Average` failed"),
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
    ///The traits a consumer of interface `Zone`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `commit`, `invalidate_<signal>`, `with_timeout`, `set_timeout` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
        pub use ::ridl_rt::face::Publish;
        pub use super::Invalidate as _;
        #[cfg(feature = "std")]
        pub use ::ridl_rt::face::Timeout;
    }
    ///The blocking face of interface `Zone`, under the crate's `std` feature: `Client`, and `serve` when the interface declares a command or a query, as `ridl_rt::task::block_on` over the async face's futures, each bounded by a timeout. What a call does is the future's; this module adds the thread's wait and the timeout.
    #[cfg(feature = "std")]
    pub mod blocking {
        fn __deadline_after(
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::option::Option<::std::time::Instant> {
            timeout.and_then(|timeout| ::std::time::Instant::now().checked_add(timeout))
        }
        ///The blocking consumer face of interface `Zone`: the async `Client` with a timeout, over the same ports. Every call is `ridl_rt::task::block_on` over the async call's future, so a call parks the calling thread until its outcome or this client's timeout. The port measures the bound of a sent call and ends the call with the expired outcome when it decides that the call is lost; a runtime that also wakes the waiter then ends a blocking call with no client timeout. `ridl-loopback` expires a call only when it is read and wakes nobody when its clock is advanced, so over it a call that no provider serves returns only at this client's timeout. The timeout is `None` until `with_timeout` or `set_timeout` sets it, and with none a call returns only with its outcome, or with the expired outcome of a port that decides the call is lost and wakes the waiter. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `with_timeout` and `set_timeout` are `ridl_rt::face::Timeout`'s, all in scope through the parent module's `prelude`.
        pub struct Client<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > {
            inner: super::Client<P>,
            timeout: ::core::option::Option<::std::time::Duration>,
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > Client<P>
        where
            super::super::Zone: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            /// The zone level.
            ///
            ///Reads signal `level`, as `Client::level` does: a read never waits.
            ///
            /// # Rules
            ///
            /// - period 10000 us
            #[deprecated(note = "use Cabin.temperature")]
            #[allow(deprecated)]
            pub fn level(
                &self,
            ) -> ::core::result::Result<
                ::ridl_rt::sample::Sample<super::super::Level>,
                ::ridl_rt::port::ReadError,
            > {
                super::Client::level(&self.inner)
            }
            /// Sets the zone level.
            ///
            ///Sends command `setLevel` and waits for its outcome, as `block_on` over `Client::set_level`. At this client's timeout a call that was never sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, and one that was sent is `Transport::Undelivered`, which this client answers because its timeout ended the wait; the port may expire the call earlier, at the member's bound. Either way nothing is left waiting at the port.
            ///
            /// # Rules
            ///
            /// - response within 1000000 us
            ///
            /// # Parameters
            ///
            /// - `level`
            ///   - range 0 ..= 100
            #[deprecated(note = "use Cabin.setLevel")]
            #[allow(deprecated)]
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
            /// The average zone level over a window of samples.
            ///
            ///Sends query `average` and waits for its outcome, as `block_on` over `Client::average`. At this client's timeout a call that was never sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, and one that was sent is `Transport::Timeout`, which this client answers because its timeout ended the wait; the port may expire the call earlier, at the member's bound. Either way nothing is left waiting at the port.
            ///
            /// # Rules
            ///
            /// - response within 3000000 us
            ///
            /// # Parameters
            ///
            /// - `window`
            ///   - range 0 ..= 100000
            #[deprecated(note = "use Cabin.average")]
            #[allow(deprecated)]
            pub fn average(
                &mut self,
                window: super::super::Window,
            ) -> ::core::result::Result<
                super::super::Average,
                ::ridl_rt::error::ClientError,
            > {
                let __deadline = __deadline_after(self.timeout);
                let mut __call = super::Client::average(&mut self.inner, window);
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
                + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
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
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Bind for Client<P>
        where
            super::super::Zone: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Port = P;
            /// Binds the face to a port, with no timeout. The port is held by value: pass a handle, or a `&mut` borrow of one.
            ///
            /// # Panics
            ///
            /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::Client`'s `new`. A program that must not panic makes the same comparison first, `port.catalog() == <Zone as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Zone` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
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
                + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Face for Client<P>
        where
            super::super::Zone: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Interface = super::super::Zone;
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::ConsumerFace for Client<P>
        where
            super::super::Zone: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        {}
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Timeout for Client<P>
        where
            super::super::Zone: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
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
        /// Serves interface `Zone`'s commands and queries with `p`, over the handler port `h`, on the calling thread, until the handler port fails or `timeout` passes: it is `block_on` over `serve`. A failure is returned as `serve`'s future resolves to it; the timeout is `Ok(())`, so a loop that also does other work can call this repeatedly. With `None` it returns only on a failure. `h` is dropped when this returns.
        ///
        /// # Panics
        ///
        /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::serve`. A program that must not panic makes the same comparison first, `h.catalog() == <Zone as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Zone` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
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
            super::super::Zone: ::ridl_rt::contract::Sizes<H::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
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
///The generated interaction face of interface `ZoneLog`.
#[allow(clippy::module_inception)]
pub mod zone_log {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct RecordCorrelation(pub ::ridl_rt::port::Correlation);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct RecallCorrelation(pub ::ridl_rt::port::Correlation);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct TallyCorrelation(pub ::ridl_rt::port::Correlation);
    #[track_caller]
    fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
        let expected = <super::ZoneLog as ::ridl_rt::contract::Interface>::CATALOG;
        if *found != *expected {
            ::core::panic!(
                "the face of interface `ZoneLog` was generated from catalog {:?}, but the port is attached to catalog {:?}",
                expected, found
            );
        }
    }
    ///The consumer face of interface `ZoneLog`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, in scope through `prelude`.
    pub struct Client<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: P,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > Client<P>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        ///Reads signal `recent` and returns its value with the provenance, the freshness and the envelope the runtime resolved. Before the first publication, and when the channel is invalidated with no prior publication, there is no payload to check and the value is the channel's init value, under `Provenance::Init` or `Provenance::Invalid(Cause::Declared)` respectively (ridl §4.4, §4.5). A payload that fails its check is reported as `Provenance::Invalid` with the detection; the runtime keeps the last good value, or the init value when there is none (`SignalReader::check_with`).
        ///
        /// # Rules
        ///
        /// - period 10000 us
        pub fn recent(
            &self,
        ) -> ::core::result::Result<
            ::ridl_rt::sample::Sample<super::Log>,
            ::ridl_rt::port::ReadError,
        > {
            let mut __buf = <super::Log as ::ridl_rt::payload::Payload<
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
                        <super::ZoneLogRecent as ::ridl_rt::contract::Signal>::init(),
                        raw.provenance,
                    )
                }
                _ => {
                    match ::ridl_rt::payload::Ref::<
                        super::Log,
                        P::Encoding,
                    >::verify(&buf[..raw.len]) {
                        Ok(checked) => (checked.decode(), raw.provenance),
                        Err(error) => {
                            (
                                <super::ZoneLogRecent as ::ridl_rt::contract::Signal>::init(),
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
        /// Sends command `record` and returns its future. The call is sent when this method runs, not when the future is first polled, and the future resolves on the outcome. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `entry`
        pub fn record(&mut self, entry: super::Log) -> RecordCall<'_, P> {
            let __arg = entry;
            let deadline = <super::ZoneLogRecord as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.now().0.saturating_add(max.0),
                ));
            let phase = match send_record(&mut self.port, self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            &mut self.port,
                            correlation.0,
                            deadline,
                        );
                    }
                    RecordPhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => RecordPhase::Unsent(__arg),
                Err(error) => RecordPhase::Failed(error),
            };
            RecordCall {
                port: &mut self.port,
                iface: self.iface,
                phase,
                deadline,
            }
        }
        /// Sends query `recall` and returns its future. The call is sent when this method runs, not when the future is first polled, and the future resolves on the outcome. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 200000 us
        ///
        /// # Parameters
        ///
        /// - `window`
        ///   - range 0 ..= 100000
        pub fn recall(&mut self, window: super::Window) -> RecallCall<'_, P> {
            let __arg = window;
            let deadline = <super::ZoneLogRecall as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.now().0.saturating_add(max.0),
                ));
            let phase = match send_recall(&mut self.port, self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            &mut self.port,
                            correlation.0,
                            deadline,
                        );
                    }
                    RecallPhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => RecallPhase::Unsent(__arg),
                Err(error) => RecallPhase::Failed(error),
            };
            RecallCall {
                port: &mut self.port,
                iface: self.iface,
                phase,
                deadline,
            }
        }
        /// Sends query `tally` and returns its future. The call is sent when this method runs, not when the future is first polled, and the future resolves on the outcome. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 200000 us
        ///
        /// # Parameters
        ///
        /// - `window`
        ///   - range 0 ..= 100000
        pub fn tally(&mut self, window: super::Window) -> TallyCall<'_, P> {
            let __arg = window;
            let deadline = <super::ZoneLogTally as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.now().0.saturating_add(max.0),
                ));
            let phase = match send_tally(&mut self.port, self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            &mut self.port,
                            correlation.0,
                            deadline,
                        );
                    }
                    TallyPhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => TallyPhase::Unsent(__arg),
                Err(error) => TallyPhase::Failed(error),
            };
            TallyCall {
                port: &mut self.port,
                iface: self.iface,
                phase,
                deadline,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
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
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Bind for Client<P>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Port = P;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <ZoneLog as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `ZoneLog` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: P) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            <super::ZoneLog as __ridl_face::__RidlFace<
                P::Encoding,
            >>::register_checks(
                &port,
                <super::ZoneLog as ::ridl_rt::contract::Interface>::NUMBER,
            );
            Client {
                port,
                iface: <super::ZoneLog as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Interface = super::ZoneLog;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
    {}
    ///The future of command `record`, returned by `Client::record`. It resolves to the delivery acknowledgment: `Ok(())`, or the outcome the provider settled; to `ClientError::Send` when the call was not sent, including `SendError::Busy` when no slot was free within the call's bound; and, once the call was sent, only to the outcome the port returns. The future hands the call's deadline to the port with `Caller::expire_at` when it sends, and the port decides when the call is lost and which expired outcome it then returns. Each poll registers its interest, reads the port once, and returns. Dropping the future while it waits for its outcome calls `Caller::forget` on the call; a future that has taken its outcome has already done so. Polling it again after it resolved panics.
    #[must_use = "the command was sent, or waits for a slot; its outcome is taken only when the future is polled"]
    pub struct RecordCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: RecordPhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum RecordPhase {
        Unsent(super::Log),
        Waiting(RecordCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > RecordCall<'_, P>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn expired(&self) -> bool {
            self.deadline.is_some_and(|deadline| self.port.now() > deadline)
        }
        #[cfg(feature = "std")]
        fn sent(&self) -> bool {
            matches!(self.phase, RecordPhase::Waiting(_))
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for RecordCall<'_, P>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<(), ::ridl_rt::error::ClientError>;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, RecordPhase::Done) {
                    RecordPhase::Done => panic!("`RecordCall` polled after completion"),
                    RecordPhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    RecordPhase::Unsent(__arg) => {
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
                        match send_record(&mut *this.port, this.iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = this.deadline {
                                    this.port.expire_at(correlation.0, deadline);
                                }
                                this.phase = RecordPhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = RecordPhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    RecordPhase::Waiting(correlation) => {
                        this.port
                            .wake_on(
                                ::ridl_rt::port::Interest::Outcome(correlation.0),
                                cx.waker(),
                            );
                        let outcome = match poll_record_ack(
                            &mut *this.port,
                            correlation,
                        ) {
                            Some(outcome) => {
                                outcome.map_err(::ridl_rt::error::ClientError::Call)
                            }
                            None => {
                                this.phase = RecordPhase::Waiting(correlation);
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
    > ::core::ops::Drop for RecordCall<'_, P> {
        fn drop(&mut self) {
            if let RecordPhase::Waiting(correlation) = &self.phase {
                self.port.forget(correlation.0);
            }
        }
    }
    ///The future of query `recall`, returned by `Client::recall`. It resolves to the decoded reply, or the outcome the provider settled; to `ClientError::Send` when the call was not sent, including `SendError::Busy` when no slot was free within the call's bound; and, once the call was sent, only to the outcome the port returns. The future hands the call's deadline to the port with `Caller::expire_at` when it sends, and the port decides when the call is lost and which expired outcome it then returns. Each poll registers its interest, reads the port once, and returns. Dropping the future while it waits for its outcome calls `Caller::forget` on the call; a future that has taken its outcome has already done so. Polling it again after it resolved panics.
    #[must_use = "the query was sent, or waits for a slot; its outcome is taken only when the future is polled"]
    pub struct RecallCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: RecallPhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum RecallPhase {
        Unsent(super::Window),
        Waiting(RecallCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > RecallCall<'_, P>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn expired(&self) -> bool {
            self.deadline.is_some_and(|deadline| self.port.now() > deadline)
        }
        #[cfg(feature = "std")]
        fn sent(&self) -> bool {
            matches!(self.phase, RecallPhase::Waiting(_))
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for RecallCall<'_, P>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<super::Log, ::ridl_rt::error::ClientError>;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, RecallPhase::Done) {
                    RecallPhase::Done => panic!("`RecallCall` polled after completion"),
                    RecallPhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    RecallPhase::Unsent(__arg) => {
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
                        match send_recall(&mut *this.port, this.iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = this.deadline {
                                    this.port.expire_at(correlation.0, deadline);
                                }
                                this.phase = RecallPhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = RecallPhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    RecallPhase::Waiting(correlation) => {
                        this.port
                            .wake_on(
                                ::ridl_rt::port::Interest::Outcome(correlation.0),
                                cx.waker(),
                            );
                        let outcome = match poll_recall_reply(
                            &mut *this.port,
                            correlation,
                        ) {
                            Ok(Some(outcome)) => {
                                outcome.map_err(::ridl_rt::error::ClientError::Call)
                            }
                            Err(error) => Err(::ridl_rt::error::ClientError::Read(error)),
                            Ok(None) => {
                                this.phase = RecallPhase::Waiting(correlation);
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
    > ::core::ops::Drop for RecallCall<'_, P> {
        fn drop(&mut self) {
            if let RecallPhase::Waiting(correlation) = &self.phase {
                self.port.forget(correlation.0);
            }
        }
    }
    ///The future of query `tally`, returned by `Client::tally`. It resolves to the decoded reply, or the outcome the provider settled; to `ClientError::Send` when the call was not sent, including `SendError::Busy` when no slot was free within the call's bound; and, once the call was sent, only to the outcome the port returns. The future hands the call's deadline to the port with `Caller::expire_at` when it sends, and the port decides when the call is lost and which expired outcome it then returns. Each poll registers its interest, reads the port once, and returns. Dropping the future while it waits for its outcome calls `Caller::forget` on the call; a future that has taken its outcome has already done so. Polling it again after it resolved panics.
    #[must_use = "the query was sent, or waits for a slot; its outcome is taken only when the future is polled"]
    pub struct TallyCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: TallyPhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum TallyPhase {
        Unsent(super::Window),
        Waiting(TallyCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > TallyCall<'_, P>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn expired(&self) -> bool {
            self.deadline.is_some_and(|deadline| self.port.now() > deadline)
        }
        #[cfg(feature = "std")]
        fn sent(&self) -> bool {
            matches!(self.phase, TallyPhase::Waiting(_))
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for TallyCall<'_, P>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<
            super::Tally,
            ::ridl_rt::error::ClientError,
        >;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, TallyPhase::Done) {
                    TallyPhase::Done => panic!("`TallyCall` polled after completion"),
                    TallyPhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    TallyPhase::Unsent(__arg) => {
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
                        match send_tally(&mut *this.port, this.iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = this.deadline {
                                    this.port.expire_at(correlation.0, deadline);
                                }
                                this.phase = TallyPhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = TallyPhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    TallyPhase::Waiting(correlation) => {
                        this.port
                            .wake_on(
                                ::ridl_rt::port::Interest::Outcome(correlation.0),
                                cx.waker(),
                            );
                        let outcome = match poll_tally_reply(
                            &mut *this.port,
                            correlation,
                        ) {
                            Ok(Some(outcome)) => {
                                outcome.map_err(::ridl_rt::error::ClientError::Call)
                            }
                            Err(error) => Err(::ridl_rt::error::ClientError::Read(error)),
                            Ok(None) => {
                                this.phase = TallyPhase::Waiting(correlation);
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
    > ::core::ops::Drop for TallyCall<'_, P> {
        fn drop(&mut self) {
            if let TallyPhase::Waiting(correlation) = &self.phase {
                self.port.forget(correlation.0);
            }
        }
    }
    pub(crate) fn send_record<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        entry: &super::Log,
    ) -> ::core::result::Result<RecordCorrelation, ::ridl_rt::port::SendError>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = entry;
        <super::ZoneLogRecord as ::ridl_rt::contract::Command>::require(__arg)
            .map_err(|()| {
                ::ridl_rt::port::SendError::Contract(
                    ::ridl_rt::error::Contract::PreconditionFailed,
                )
            })?;
        let mut __buf = <super::Log as ::ridl_rt::payload::Payload<P::Encoding>>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let bytes = match ::ridl_rt::payload::Ref::<
            super::Log,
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
                    "encoding `Log` needs {} bytes and the argument buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                    needed, available
                )
            }
            Err(_) => unreachable!("encoding `Log` failed"),
        };
        __port
            .command(
                __iface,
                ::ridl_rt::contract::Ordinal(2u32),
                bytes,
                ::core::option::Option::None,
            )
            .map(RecordCorrelation)
    }
    pub(crate) fn poll_record_ack<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        port: &mut P,
        correlation: RecordCorrelation,
    ) -> ::core::option::Option<::core::result::Result<(), ::ridl_rt::error::CallError>>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        port.ack(correlation.0)
    }
    pub(crate) fn send_recall<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        window: &super::Window,
    ) -> ::core::result::Result<RecallCorrelation, ::ridl_rt::port::SendError>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = window;
        <super::ZoneLogRecall as ::ridl_rt::contract::Query>::require(__arg)
            .map_err(|()| {
                ::ridl_rt::port::SendError::Contract(
                    ::ridl_rt::error::Contract::PreconditionFailed,
                )
            })?;
        let mut __buf = <super::Window as ::ridl_rt::payload::Payload<
            P::Encoding,
        >>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let bytes = match ::ridl_rt::payload::Ref::<
            super::Window,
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
                    "encoding `Window` needs {} bytes and the argument buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                    needed, available
                )
            }
            Err(_) => unreachable!("encoding `Window` failed"),
        };
        __port
            .query(
                __iface,
                ::ridl_rt::contract::Ordinal(3u32),
                bytes,
                ::core::option::Option::None,
            )
            .map(RecallCorrelation)
    }
    pub(crate) fn poll_recall_reply<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller,
    >(
        port: &mut P,
        correlation: RecallCorrelation,
    ) -> ::core::result::Result<
        ::core::option::Option<
            ::core::result::Result<super::Log, ::ridl_rt::error::CallError>,
        >,
        ::ridl_rt::port::ReadError,
    >
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let mut __buf = <super::Log as ::ridl_rt::payload::Payload<P::Encoding>>::BUFFER;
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
                            super::Log,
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
    pub(crate) fn send_tally<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        window: &super::Window,
    ) -> ::core::result::Result<TallyCorrelation, ::ridl_rt::port::SendError>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = window;
        <super::ZoneLogTally as ::ridl_rt::contract::Query>::require(__arg)
            .map_err(|()| {
                ::ridl_rt::port::SendError::Contract(
                    ::ridl_rt::error::Contract::PreconditionFailed,
                )
            })?;
        let mut __buf = <super::Window as ::ridl_rt::payload::Payload<
            P::Encoding,
        >>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let bytes = match ::ridl_rt::payload::Ref::<
            super::Window,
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
                    "encoding `Window` needs {} bytes and the argument buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                    needed, available
                )
            }
            Err(_) => unreachable!("encoding `Window` failed"),
        };
        __port
            .query(
                __iface,
                ::ridl_rt::contract::Ordinal(4u32),
                bytes,
                ::core::option::Option::None,
            )
            .map(TallyCorrelation)
    }
    pub(crate) fn poll_tally_reply<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller,
    >(
        port: &mut P,
        correlation: TallyCorrelation,
    ) -> ::core::result::Result<
        ::core::option::Option<
            ::core::result::Result<super::Tally, ::ridl_rt::error::CallError>,
        >,
        ::ridl_rt::port::ReadError,
    >
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let mut __buf = <super::Tally as ::ridl_rt::payload::Payload<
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
                            super::Tally,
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
    ///Stages the invalid state of one signal of interface `ZoneLog`: one method per signal, implemented by `Publisher`. A trait rather than inherent methods so that a member of the interface may be named `invalidate<Signal>`; `prelude` brings it into scope anonymously.
    pub trait Invalidate {
        ///Stages the invalid state for signal `recent`, with `Cause::Declared`. It is published by `commit`.
        fn invalidate_recent(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError>;
    }
    ///The provider face of interface `ZoneLog`'s signals and events. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `commit` is `ridl_rt::face::Publish`'s and `invalidate_<signal>` is this module's `Invalidate`'s, all in scope through `prelude`.
    pub struct Publisher<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter> {
        port: W,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter> Publisher<W>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        ///Stages a new value for signal `recent`. It is published by `commit`.
        ///
        /// # Rules
        ///
        /// - period 10000 us
        pub fn recent(
            &mut self,
            value: super::Log,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError> {
            let mut __buf = <super::Log as ::ridl_rt::payload::Payload<
                W::Encoding,
            >>::BUFFER;
            let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
                &mut __buf,
            );
            let bytes = match ::ridl_rt::payload::Ref::<
                super::Log,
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
                        "encoding `Log` needs {} bytes and the payload buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                        needed, available
                    )
                }
                Err(_) => unreachable!("encoding `Log` failed"),
            };
            self.port.set(self.iface, ::ridl_rt::contract::Ordinal(1u32), bytes)
        }
    }
    impl<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter> Publisher<W> {
        #[allow(dead_code)]
        pub(crate) fn __ridl_view(
            port: W,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) -> Self {
            Publisher { port, iface }
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter,
    > ::ridl_rt::face::Bind for Publisher<W>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        type Port = W;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <ZoneLog as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `ZoneLog` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: W) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            Publisher {
                port,
                iface: <super::ZoneLog as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter,
    > ::ridl_rt::face::Face for Publisher<W>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        type Interface = super::ZoneLog;
    }
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter,
    > ::ridl_rt::face::ProviderFace for Publisher<W>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<W::Encoding>,
    {}
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter,
    > ::ridl_rt::face::Publish for Publisher<W>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        /// Publishes the staged signal changes: every change staged
        /// through this publisher and through each of its views when
        /// this is the publisher of its interface, and only the
        /// changes staged under this instance's interface number
        /// when this is the view of one instance.
        fn commit(&mut self) {
            if self.iface == <super::ZoneLog as ::ridl_rt::contract::Interface>::NUMBER {
                self.port.commit()
            } else {
                self.port.commit_interface(self.iface)
            }
        }
    }
    impl<W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter> Invalidate
    for Publisher<W>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        fn invalidate_recent(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError> {
            self.port.invalidate(self.iface, ::ridl_rt::contract::Ordinal(1u32))
        }
    }
    /// What an application implements to serve interface `ZoneLog`'s calls.
    ///
    /// An argument is taken by reference because `serve` reads it again when it evaluates a query's `ensure` clauses.
    pub trait Provider {
        ///Serves command `record`. It returns nothing: a command has no failure the application reports (ridl §6.1). Arguments that break their typl constraints or the `require` clauses never reach it.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `entry`
        fn record(&mut self, entry: &super::Log);
        ///Serves query `recall`. A reply that breaks an `ensure` clause is discarded by `serve`, which settles `ContractBroken` instead.
        ///
        /// # Rules
        ///
        /// - response within 200000 us
        ///
        /// # Parameters
        ///
        /// - `window`
        ///   - range 0 ..= 100000
        fn recall(&mut self, window: &super::Window) -> super::Log;
        ///Serves query `tally`. A reply that breaks an `ensure` clause is discarded by `serve`, which settles `ContractBroken` instead.
        ///
        /// # Rules
        ///
        /// - response within 200000 us
        ///
        /// # Parameters
        ///
        /// - `window`
        ///   - range 0 ..= 100000
        fn tally(&mut self, window: &super::Window) -> super::Tally;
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
        super::ZoneLog: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        if buf.len()
            < <super::ZoneLog as ::ridl_rt::contract::Sizes<
                H::Encoding,
            >>::MAX_BUFFER_SIZE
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
                        != <super::ZoneLog as ::ridl_rt::contract::Interface>::NUMBER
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
                        <super::ZoneLog as __ridl_face::__RidlFace<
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
    /// Serves interface `ZoneLog`'s commands and queries with `p`, over the handler port `h`, and returns the future that does the serving. `Handler::serve` is called with the interface's command and query ordinals when this function runs; a refusal is a future that is ready with `ProviderError::Serve`. Each poll of the future registers its interest in the interface's claims, then takes and settles the claims the handler has, at most 32 in one poll, so that one poll does not hold a single-threaded executor while callers keep sending. A poll that took 32 claims wakes the future's waker and is `Pending`, so the executor polls it again after other tasks have run; a poll that found no claim left before 32 is `Pending` without waking it. Under `ridl_rt::task::noop_waker` that wake is discarded, so a frame loop that polls the future once per frame settles at most 32 claims per frame; a frame loop that polls with `ridl_rt::task::flag_waker` polls again while its flag was set, up to the loop's own limit of polls per frame. The future resolves only when the handler port fails, to `ProviderError::Claim`; every claim settled before the failure stays settled. `h` is held by value and `p` by `&mut` until the future is dropped.
    ///
    /// # Panics
    ///
    /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before `Handler::serve` is called. A program that must not panic makes the same comparison first, `h.catalog() == <ZoneLog as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `ZoneLog` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
    #[track_caller]
    pub fn serve<H, P>(mut h: H, p: &mut P) -> Serve<'_, H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
        super::ZoneLog: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        check_catalog(::ridl_rt::port::Attached::catalog(&h));
        let state = match h
            .serve(
                <super::ZoneLog as ::ridl_rt::contract::Interface>::NUMBER,
                &[
                    ::ridl_rt::contract::Ordinal(2u32),
                    ::ridl_rt::contract::Ordinal(3u32),
                    ::ridl_rt::contract::Ordinal(4u32),
                ],
            )
        {
            Ok(()) => ServeState::Serving,
            Err(error) => ServeState::Refused(error),
        };
        Serve {
            handler: h,
            provider: p,
            buf: <super::ZoneLog as ::ridl_rt::contract::Sizes<
                H::Encoding,
            >>::CLAIM_BUFFER,
            state,
        }
    }
    ///The future `serve` returns over interface `ZoneLog`. It holds the handler, the provider, and the claim buffer of `<ZoneLog as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the encoding the handler port carries. It never resolves to `Ok`, and polling it again after it resolved panics.
    #[must_use = "claims are served only while the future is polled"]
    pub struct Serve<
        'a,
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    >
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<H::Encoding>,
    {
        handler: H,
        provider: &'a mut P,
        buf: <super::ZoneLog as ::ridl_rt::contract::Sizes<H::Encoding>>::ClaimBuffer,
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
        super::ZoneLog: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<H::Encoding>,
    {}
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    > ::core::future::Future for Serve<'_, H, P>
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Log: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Tally: ::ridl_rt::payload::Payload<H::Encoding>,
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
                                <super::ZoneLog as ::ridl_rt::contract::Interface>::NUMBER,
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
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::ZoneLog
    where
        super::ZoneLog: ::ridl_rt::contract::Sizes<E>,
        super::Log: ::ridl_rt::payload::Payload<E>,
        super::Window: ::ridl_rt::payload::Payload<E>,
        super::Tally: ::ridl_rt::payload::Payload<E>,
    {
        fn register_checks<P: ::ridl_rt::port::SignalReader>(
            port: &P,
            iface: ::ridl_rt::contract::InterfaceNo,
        ) {
            ::ridl_rt::port::SignalReader::check_with(
                port,
                iface,
                ::ridl_rt::contract::Ordinal(1u32),
                ::ridl_rt::payload::check::<super::Log, E>,
            );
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
                ::ridl_rt::contract::Ordinal(2u32) => {
                    let decoded = match ::ridl_rt::payload::Ref::<
                        super::Log,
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
                            match <super::ZoneLogRecord as ::ridl_rt::contract::Command>::require(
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
                                    Provider::record(&mut *p, &__arg);
                                    accepted
                                }
                            }
                        }
                    }
                }
                ::ridl_rt::contract::Ordinal(3u32) => {
                    let decoded = match ::ridl_rt::payload::Ref::<
                        super::Window,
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
                            match <super::ZoneLogRecall as ::ridl_rt::contract::Query>::require(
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
                                    let reply = Provider::recall(&mut *p, &__arg);
                                    match <super::ZoneLogRecall as ::ridl_rt::contract::Query>::ensure(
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
                                                super::Log,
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
                                                        "encoding `Log` needs {} bytes and the dispatch buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                                                        needed, available
                                                    )
                                                }
                                                Err(_) => unreachable!("encoding `Log` failed"),
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                ::ridl_rt::contract::Ordinal(4u32) => {
                    let decoded = match ::ridl_rt::payload::Ref::<
                        super::Window,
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
                            match <super::ZoneLogTally as ::ridl_rt::contract::Query>::require(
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
                                    let reply = Provider::tally(&mut *p, &__arg);
                                    match <super::ZoneLogTally as ::ridl_rt::contract::Query>::ensure(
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
                                                super::Tally,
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
                                                        "encoding `Tally` needs {} bytes and the dispatch buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                                                        needed, available
                                                    )
                                                }
                                                Err(_) => unreachable!("encoding `Tally` failed"),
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
    ///The traits a consumer of interface `ZoneLog`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `commit`, `invalidate_<signal>`, `with_timeout`, `set_timeout` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
        pub use ::ridl_rt::face::Publish;
        pub use super::Invalidate as _;
        #[cfg(feature = "std")]
        pub use ::ridl_rt::face::Timeout;
    }
    ///The blocking face of interface `ZoneLog`, under the crate's `std` feature: `Client`, and `serve` when the interface declares a command or a query, as `ridl_rt::task::block_on` over the async face's futures, each bounded by a timeout. What a call does is the future's; this module adds the thread's wait and the timeout.
    #[cfg(feature = "std")]
    pub mod blocking {
        fn __deadline_after(
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::option::Option<::std::time::Instant> {
            timeout.and_then(|timeout| ::std::time::Instant::now().checked_add(timeout))
        }
        ///The blocking consumer face of interface `ZoneLog`: the async `Client` with a timeout, over the same ports. Every call is `ridl_rt::task::block_on` over the async call's future, so a call parks the calling thread until its outcome or this client's timeout. The port measures the bound of a sent call and ends the call with the expired outcome when it decides that the call is lost; a runtime that also wakes the waiter then ends a blocking call with no client timeout. `ridl-loopback` expires a call only when it is read and wakes nobody when its clock is advanced, so over it a call that no provider serves returns only at this client's timeout. The timeout is `None` until `with_timeout` or `set_timeout` sets it, and with none a call returns only with its outcome, or with the expired outcome of a port that decides the call is lost and wakes the waiter. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `with_timeout` and `set_timeout` are `ridl_rt::face::Timeout`'s, all in scope through the parent module's `prelude`.
        pub struct Client<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > {
            inner: super::Client<P>,
            timeout: ::core::option::Option<::std::time::Duration>,
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > Client<P>
        where
            super::super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            ///Reads signal `recent`, as `Client::recent` does: a read never waits.
            ///
            /// # Rules
            ///
            /// - period 10000 us
            pub fn recent(
                &self,
            ) -> ::core::result::Result<
                ::ridl_rt::sample::Sample<super::super::Log>,
                ::ridl_rt::port::ReadError,
            > {
                super::Client::recent(&self.inner)
            }
            ///Sends command `record` and waits for its outcome, as `block_on` over `Client::record`. At this client's timeout a call that was never sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, and one that was sent is `Transport::Undelivered`, which this client answers because its timeout ended the wait; the port may expire the call earlier, at the member's bound. Either way nothing is left waiting at the port.
            ///
            /// # Rules
            ///
            /// - response within 1000000 us
            ///
            /// # Parameters
            ///
            /// - `entry`
            pub fn record(
                &mut self,
                entry: super::super::Log,
            ) -> ::core::result::Result<(), ::ridl_rt::error::ClientError> {
                let __deadline = __deadline_after(self.timeout);
                let mut __call = super::Client::record(&mut self.inner, entry);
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
            ///Sends query `recall` and waits for its outcome, as `block_on` over `Client::recall`. At this client's timeout a call that was never sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, and one that was sent is `Transport::Timeout`, which this client answers because its timeout ended the wait; the port may expire the call earlier, at the member's bound. Either way nothing is left waiting at the port.
            ///
            /// # Rules
            ///
            /// - response within 200000 us
            ///
            /// # Parameters
            ///
            /// - `window`
            ///   - range 0 ..= 100000
            pub fn recall(
                &mut self,
                window: super::super::Window,
            ) -> ::core::result::Result<
                super::super::Log,
                ::ridl_rt::error::ClientError,
            > {
                let __deadline = __deadline_after(self.timeout);
                let mut __call = super::Client::recall(&mut self.inner, window);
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
            ///Sends query `tally` and waits for its outcome, as `block_on` over `Client::tally`. At this client's timeout a call that was never sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, and one that was sent is `Transport::Timeout`, which this client answers because its timeout ended the wait; the port may expire the call earlier, at the member's bound. Either way nothing is left waiting at the port.
            ///
            /// # Rules
            ///
            /// - response within 200000 us
            ///
            /// # Parameters
            ///
            /// - `window`
            ///   - range 0 ..= 100000
            pub fn tally(
                &mut self,
                window: super::super::Window,
            ) -> ::core::result::Result<
                super::super::Tally,
                ::ridl_rt::error::ClientError,
            > {
                let __deadline = __deadline_after(self.timeout);
                let mut __call = super::Client::tally(&mut self.inner, window);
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
                + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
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
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Bind for Client<P>
        where
            super::super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Port = P;
            /// Binds the face to a port, with no timeout. The port is held by value: pass a handle, or a `&mut` borrow of one.
            ///
            /// # Panics
            ///
            /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::Client`'s `new`. A program that must not panic makes the same comparison first, `port.catalog() == <ZoneLog as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `ZoneLog` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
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
                + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Face for Client<P>
        where
            super::super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Interface = super::super::ZoneLog;
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::ConsumerFace for Client<P>
        where
            super::super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
        {}
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
                + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Timeout for Client<P>
        where
            super::super::ZoneLog: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Log: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Tally: ::ridl_rt::payload::Payload<P::Encoding>,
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
        /// Serves interface `ZoneLog`'s commands and queries with `p`, over the handler port `h`, on the calling thread, until the handler port fails or `timeout` passes: it is `block_on` over `serve`. A failure is returned as `serve`'s future resolves to it; the timeout is `Ok(())`, so a loop that also does other work can call this repeatedly. With `None` it returns only on a failure. `h` is dropped when this returns.
        ///
        /// # Panics
        ///
        /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::serve`. A program that must not panic makes the same comparison first, `h.catalog() == <ZoneLog as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `ZoneLog` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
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
            super::super::ZoneLog: ::ridl_rt::contract::Sizes<H::Encoding>,
            super::super::Log: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Tally: ::ridl_rt::payload::Payload<H::Encoding>,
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
///The generated interaction face of interface `ZonePayload`.
#[allow(clippy::module_inception)]
pub mod zone_payload {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct ReadCorrelation(pub ::ridl_rt::port::Correlation);
    #[track_caller]
    fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
        let expected = <super::ZonePayload as ::ridl_rt::contract::Interface>::CATALOG;
        if *found != *expected {
            ::core::panic!(
                "the face of interface `ZonePayload` was generated from catalog {:?}, but the port is attached to catalog {:?}",
                expected, found
            );
        }
    }
    ///The consumer face of interface `ZonePayload`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, in scope through `prelude`.
    pub struct Client<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: P,
        iface: ::ridl_rt::contract::InterfaceNo,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > Client<P>
    where
        super::ZonePayload: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::InlinePayload: ::ridl_rt::payload::Payload<P::Encoding>,
    {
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
        /// - `window`
        ///   - range 0 ..= 100000
        pub fn read(&mut self, window: super::Window) -> ReadCall<'_, P> {
            let __arg = window;
            let deadline = <super::ZonePayloadRead as ::ridl_rt::contract::Interaction>::MEMBER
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
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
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
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Bind for Client<P>
    where
        super::ZonePayload: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::InlinePayload: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Port = P;
        /// Binds the face to a port. The port is held by value: pass a handle, or a `&mut` borrow of one.
        ///
        /// # Panics
        ///
        /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before the port is stored. A program that must not panic makes the same comparison first, `port.catalog() == <ZonePayload as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `ZonePayload` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
        #[track_caller]
        fn new(port: P) -> Self {
            check_catalog(::ridl_rt::port::Attached::catalog(&port));
            Client {
                port,
                iface: <super::ZonePayload as ::ridl_rt::contract::Interface>::NUMBER,
            }
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Face for Client<P>
    where
        super::ZonePayload: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::InlinePayload: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Interface = super::ZonePayload;
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::ConsumerFace for Client<P>
    where
        super::ZonePayload: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::InlinePayload: ::ridl_rt::payload::Payload<P::Encoding>,
    {}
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
        Unsent(super::Window),
        Waiting(ReadCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ReadCall<'_, P>
    where
        super::ZonePayload: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::InlinePayload: ::ridl_rt::payload::Payload<P::Encoding>,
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
        super::ZonePayload: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::InlinePayload: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<
            super::InlinePayload,
            ::ridl_rt::error::ClientError,
        >;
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
    pub(crate) fn send_read<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        window: &super::Window,
    ) -> ::core::result::Result<ReadCorrelation, ::ridl_rt::port::SendError>
    where
        super::ZonePayload: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::InlinePayload: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = window;
        <super::ZonePayloadRead as ::ridl_rt::contract::Query>::require(__arg)
            .map_err(|()| {
                ::ridl_rt::port::SendError::Contract(
                    ::ridl_rt::error::Contract::PreconditionFailed,
                )
            })?;
        let mut __buf = <super::Window as ::ridl_rt::payload::Payload<
            P::Encoding,
        >>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let bytes = match ::ridl_rt::payload::Ref::<
            super::Window,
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
                    "encoding `Window` needs {} bytes and the argument buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                    needed, available
                )
            }
            Err(_) => unreachable!("encoding `Window` failed"),
        };
        __port
            .query(
                __iface,
                ::ridl_rt::contract::Ordinal(1u32),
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
            ::core::result::Result<super::InlinePayload, ::ridl_rt::error::CallError>,
        >,
        ::ridl_rt::port::ReadError,
    >
    where
        super::ZonePayload: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::InlinePayload: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let mut __buf = <super::InlinePayload as ::ridl_rt::payload::Payload<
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
                            super::InlinePayload,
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
    /// What an application implements to serve interface `ZonePayload`'s calls.
    ///
    /// An argument is taken by reference because `serve` reads it again when it evaluates a query's `ensure` clauses.
    pub trait Provider {
        ///Serves query `read`. A reply that breaks an `ensure` clause is discarded by `serve`, which settles `ContractBroken` instead.
        ///
        /// # Rules
        ///
        /// - response within 200000 us
        ///
        /// # Parameters
        ///
        /// - `window`
        ///   - range 0 ..= 100000
        fn read(&mut self, window: &super::Window) -> super::InlinePayload;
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
        super::ZonePayload: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::InlinePayload: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        if buf.len()
            < <super::ZonePayload as ::ridl_rt::contract::Sizes<
                H::Encoding,
            >>::MAX_BUFFER_SIZE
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
                        != <super::ZonePayload as ::ridl_rt::contract::Interface>::NUMBER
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
                        <super::ZonePayload as __ridl_face::__RidlFace<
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
    /// Serves interface `ZonePayload`'s commands and queries with `p`, over the handler port `h`, and returns the future that does the serving. `Handler::serve` is called with the interface's command and query ordinals when this function runs; a refusal is a future that is ready with `ProviderError::Serve`. Each poll of the future registers its interest in the interface's claims, then takes and settles the claims the handler has, at most 32 in one poll, so that one poll does not hold a single-threaded executor while callers keep sending. A poll that took 32 claims wakes the future's waker and is `Pending`, so the executor polls it again after other tasks have run; a poll that found no claim left before 32 is `Pending` without waking it. Under `ridl_rt::task::noop_waker` that wake is discarded, so a frame loop that polls the future once per frame settles at most 32 claims per frame; a frame loop that polls with `ridl_rt::task::flag_waker` polls again while its flag was set, up to the loop's own limit of polls per frame. The future resolves only when the handler port fails, to `ProviderError::Claim`; every claim settled before the failure stays settled. `h` is held by value and `p` by `&mut` until the future is dropped.
    ///
    /// # Panics
    ///
    /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before `Handler::serve` is called. A program that must not panic makes the same comparison first, `h.catalog() == <ZonePayload as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `ZonePayload` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
    #[track_caller]
    pub fn serve<H, P>(mut h: H, p: &mut P) -> Serve<'_, H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
        super::ZonePayload: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::InlinePayload: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        check_catalog(::ridl_rt::port::Attached::catalog(&h));
        let state = match h
            .serve(
                <super::ZonePayload as ::ridl_rt::contract::Interface>::NUMBER,
                &[::ridl_rt::contract::Ordinal(1u32)],
            )
        {
            Ok(()) => ServeState::Serving,
            Err(error) => ServeState::Refused(error),
        };
        Serve {
            handler: h,
            provider: p,
            buf: <super::ZonePayload as ::ridl_rt::contract::Sizes<
                H::Encoding,
            >>::CLAIM_BUFFER,
            state,
        }
    }
    ///The future `serve` returns over interface `ZonePayload`. It holds the handler, the provider, and the claim buffer of `<ZonePayload as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the encoding the handler port carries. It never resolves to `Ok`, and polling it again after it resolved panics.
    #[must_use = "claims are served only while the future is polled"]
    pub struct Serve<
        'a,
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    >
    where
        super::ZonePayload: ::ridl_rt::contract::Sizes<H::Encoding>,
    {
        handler: H,
        provider: &'a mut P,
        buf: <super::ZonePayload as ::ridl_rt::contract::Sizes<
            H::Encoding,
        >>::ClaimBuffer,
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
        super::ZonePayload: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::InlinePayload: ::ridl_rt::payload::Payload<H::Encoding>,
    {}
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    > ::core::future::Future for Serve<'_, H, P>
    where
        super::ZonePayload: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::InlinePayload: ::ridl_rt::payload::Payload<H::Encoding>,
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
                                <super::ZonePayload as ::ridl_rt::contract::Interface>::NUMBER,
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
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E>
    for super::ZonePayload
    where
        super::ZonePayload: ::ridl_rt::contract::Sizes<E>,
        super::Window: ::ridl_rt::payload::Payload<E>,
        super::InlinePayload: ::ridl_rt::payload::Payload<E>,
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
                        super::Window,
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
                            match <super::ZonePayloadRead as ::ridl_rt::contract::Query>::require(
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
                                    match <super::ZonePayloadRead as ::ridl_rt::contract::Query>::ensure(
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
                                                super::InlinePayload,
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
                                                        "encoding `InlinePayload` needs {} bytes and the dispatch buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                                                        needed, available
                                                    )
                                                }
                                                Err(_) => unreachable!("encoding `InlinePayload` failed"),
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
    ///The traits a consumer of interface `ZonePayload`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `with_timeout`, `set_timeout` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
        #[cfg(feature = "std")]
        pub use ::ridl_rt::face::Timeout;
    }
    ///The blocking face of interface `ZonePayload`, under the crate's `std` feature: `Client`, and `serve` when the interface declares a command or a query, as `ridl_rt::task::block_on` over the async face's futures, each bounded by a timeout. What a call does is the future's; this module adds the thread's wait and the timeout.
    #[cfg(feature = "std")]
    pub mod blocking {
        fn __deadline_after(
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::option::Option<::std::time::Instant> {
            timeout.and_then(|timeout| ::std::time::Instant::now().checked_add(timeout))
        }
        ///The blocking consumer face of interface `ZonePayload`: the async `Client` with a timeout, over the same ports. Every call is `ridl_rt::task::block_on` over the async call's future, so a call parks the calling thread until its outcome or this client's timeout. The port measures the bound of a sent call and ends the call with the expired outcome when it decides that the call is lost; a runtime that also wakes the waiter then ends a blocking call with no client timeout. `ridl-loopback` expires a call only when it is read and wakes nobody when its clock is advanced, so over it a call that no provider serves returns only at this client's timeout. The timeout is `None` until `with_timeout` or `set_timeout` sets it, and with none a call returns only with its outcome, or with the expired outcome of a port that decides the call is lost and wakes the waiter. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `with_timeout` and `set_timeout` are `ridl_rt::face::Timeout`'s, all in scope through the parent module's `prelude`.
        pub struct Client<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > {
            inner: super::Client<P>,
            timeout: ::core::option::Option<::std::time::Duration>,
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > Client<P>
        where
            super::super::ZonePayload: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::InlinePayload: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            ///Sends query `read` and waits for its outcome, as `block_on` over `Client::read`. At this client's timeout a call that was never sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, and one that was sent is `Transport::Timeout`, which this client answers because its timeout ended the wait; the port may expire the call earlier, at the member's bound. Either way nothing is left waiting at the port.
            ///
            /// # Rules
            ///
            /// - response within 200000 us
            ///
            /// # Parameters
            ///
            /// - `window`
            ///   - range 0 ..= 100000
            pub fn read(
                &mut self,
                window: super::super::Window,
            ) -> ::core::result::Result<
                super::super::InlinePayload,
                ::ridl_rt::error::ClientError,
            > {
                let __deadline = __deadline_after(self.timeout);
                let mut __call = super::Client::read(&mut self.inner, window);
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
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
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
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Bind for Client<P>
        where
            super::super::ZonePayload: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::InlinePayload: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Port = P;
            /// Binds the face to a port, with no timeout. The port is held by value: pass a handle, or a `&mut` borrow of one.
            ///
            /// # Panics
            ///
            /// Panics when `port` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::Client`'s `new`. A program that must not panic makes the same comparison first, `port.catalog() == <ZonePayload as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `ZonePayload` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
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
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Face for Client<P>
        where
            super::super::ZonePayload: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::InlinePayload: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Interface = super::super::ZonePayload;
        }
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::ConsumerFace for Client<P>
        where
            super::super::ZonePayload: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::InlinePayload: ::ridl_rt::payload::Payload<P::Encoding>,
        {}
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Timeout for Client<P>
        where
            super::super::ZonePayload: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::InlinePayload: ::ridl_rt::payload::Payload<P::Encoding>,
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
        /// Serves interface `ZonePayload`'s commands and queries with `p`, over the handler port `h`, on the calling thread, until the handler port fails or `timeout` passes: it is `block_on` over `serve`. A failure is returned as `serve`'s future resolves to it; the timeout is `Ok(())`, so a loop that also does other work can call this repeatedly. With `None` it returns only on a failure. `h` is dropped when this returns.
        ///
        /// # Panics
        ///
        /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, by `super::serve`. A program that must not panic makes the same comparison first, `h.catalog() == <ZonePayload as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `ZonePayload` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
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
            super::super::ZonePayload: ::ridl_rt::contract::Sizes<H::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::InlinePayload: ::ridl_rt::payload::Payload<H::Encoding>,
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
/// A panel declared as an inline service.
///
///The generated interaction face of service `Panel`.
#[allow(clippy::module_inception)]
pub mod panel {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct SetLevelCorrelation(pub ::ridl_rt::port::Correlation);
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub(crate) struct AverageCorrelation(pub ::ridl_rt::port::Correlation);
    #[track_caller]
    fn check_catalog(found: &::ridl_rt::contract::CatalogRef) {
        let expected = <super::Panel as ::ridl_rt::contract::Interface>::CATALOG;
        if *found != *expected {
            ::core::panic!(
                "the face of service `Panel` was generated from catalog {:?}, but the port is attached to catalog {:?}",
                expected, found
            );
        }
    }
    ///Starts delivery of one event of service `Panel`: one method per event, implemented by `Client` and by `blocking::Client`. A trait rather than inherent methods so that a member of the interface may be named `subscribe<Event>`; `prelude` brings it into scope anonymously.
    pub trait Subscribe {
        ///Starts delivery of event `tripped`.
        fn subscribe_tripped(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::SubscribeError>;
    }
    ///The consumer face of service `Panel`, generic over exactly the ports the interface's interactions need. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `next_event` is `ridl_rt::face::Events`'s and `subscribe_<event>` is this module's `Subscribe`'s, all in scope through `prelude`.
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
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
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
                        <super::PanelLevel as ::ridl_rt::contract::Signal>::init(),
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
                                <super::PanelLevel as ::ridl_rt::contract::Signal>::init(),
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
        /// Sends command `setLevel` and returns its future. The call is sent when this method runs, not when the future is first polled, and the future resolves on the outcome. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `level`
        ///   - range 0 ..= 100
        pub fn set_level(&mut self, level: super::Level) -> SetLevelCall<'_, P> {
            let __arg = level;
            let deadline = <super::PanelSetLevel as ::ridl_rt::contract::Interaction>::MEMBER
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
        /// Sends query `average` and returns its future. The call is sent when this method runs, not when the future is first polled, and the future resolves on the outcome. A `require` clause that fails, or a send failure other than `SendError::Busy`, is a future that is ready with `ClientError::Send` and sends nothing. `SendError::Busy` is a future that waits for a free slot and sends on a later poll.
        ///
        /// The call's bound is the member's `max`, measured from the port's clock when this method runs; a member with no `max` waits without a bound. The deadline is handed to the port with `Caller::expire_at` when the call is sent, by this method or by the poll that sends it after `SendError::Busy`, and the port decides when the call is lost and which expired outcome it returns; the future resolves only to what the port returns. The future holds this client's port until it is dropped.
        ///
        /// # Rules
        ///
        /// - response within 3000000 us
        ///
        /// # Parameters
        ///
        /// - `window`
        ///   - range 0 ..= 100000
        pub fn average(&mut self, window: super::Window) -> AverageCall<'_, P> {
            let __arg = window;
            let deadline = <super::PanelAverage as ::ridl_rt::contract::Interaction>::MEMBER
                .call_deadline()
                .map(|max| ::ridl_rt::sample::Timestamp(
                    self.port.now().0.saturating_add(max.0),
                ));
            let phase = match send_average(&mut self.port, self.iface, &__arg) {
                Ok(correlation) => {
                    if let Some(deadline) = deadline {
                        ::ridl_rt::port::Caller::expire_at(
                            &mut self.port,
                            correlation.0,
                            deadline,
                        );
                    }
                    AveragePhase::Waiting(correlation)
                }
                Err(::ridl_rt::port::SendError::Busy) => AveragePhase::Unsent(__arg),
                Err(error) => AveragePhase::Failed(error),
            };
            AverageCall {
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
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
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
            <super::Panel as __ridl_face::__RidlFace<
                P::Encoding,
            >>::register_checks(
                &port,
                <super::Panel as ::ridl_rt::contract::Interface>::NUMBER,
            );
            Client {
                port,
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
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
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
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {}
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
    > ::ridl_rt::face::Events for Client<P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Next<'a> = NextEvent<'a, P> where Self: 'a;
        /// Takes the next occurrence of any subscribed event of service `Panel`, routed to its variant by ordinal, as a future: it resolves when an occurrence is waiting and is `Pending` while none is. One method serves every event, because the payload type is not known until the occurrence's ordinal is read. The future holds this client's port until it is dropped.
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
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        ///Starts delivery of event `tripped`.
        ///
        /// # Rules
        ///
        /// - interval 100000 ..= 1000000 us
        fn subscribe_tripped(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::SubscribeError> {
            self.port.subscribe(self.iface, &[::ridl_rt::contract::Ordinal(2u32)])
        }
    }
    ///One occurrence of an event of service `Panel`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Event {
        ///An occurrence of event `tripped`.
        Tripped(::ridl_rt::sample::Occurrence<super::Warning>),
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
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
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
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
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
    ///The future of query `average`, returned by `Client::average`. It resolves to the decoded reply, or the outcome the provider settled; to `ClientError::Send` when the call was not sent, including `SendError::Busy` when no slot was free within the call's bound; and, once the call was sent, only to the outcome the port returns. The future hands the call's deadline to the port with `Caller::expire_at` when it sends, and the port decides when the call is lost and which expired outcome it then returns. Each poll registers its interest, reads the port once, and returns. Dropping the future while it waits for its outcome calls `Caller::forget` on the call; a future that has taken its outcome has already done so. Polling it again after it resolved panics.
    #[must_use = "the query was sent, or waits for a slot; its outcome is taken only when the future is polled"]
    pub struct AverageCall<
        'a,
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > {
        port: &'a mut P,
        iface: ::ridl_rt::contract::InterfaceNo,
        phase: AveragePhase,
        deadline: ::core::option::Option<::ridl_rt::sample::Timestamp>,
    }
    enum AveragePhase {
        Unsent(super::Window),
        Waiting(AverageCorrelation),
        Failed(::ridl_rt::port::SendError),
        Done,
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > AverageCall<'_, P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        fn expired(&self) -> bool {
            self.deadline.is_some_and(|deadline| self.port.now() > deadline)
        }
        #[cfg(feature = "std")]
        fn sent(&self) -> bool {
            matches!(self.phase, AveragePhase::Waiting(_))
        }
    }
    impl<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
    > ::core::future::Future for AverageCall<'_, P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        type Output = ::core::result::Result<
            super::Average,
            ::ridl_rt::error::ClientError,
        >;
        fn poll(
            self: ::core::pin::Pin<&mut Self>,
            cx: &mut ::core::task::Context<'_>,
        ) -> ::core::task::Poll<Self::Output> {
            let this = self.get_mut();
            loop {
                match ::core::mem::replace(&mut this.phase, AveragePhase::Done) {
                    AveragePhase::Done => panic!("`AverageCall` polled after completion"),
                    AveragePhase::Failed(error) => {
                        return ::core::task::Poll::Ready(
                            Err(::ridl_rt::error::ClientError::Send(error)),
                        );
                    }
                    AveragePhase::Unsent(__arg) => {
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
                        match send_average(&mut *this.port, this.iface, &__arg) {
                            Ok(correlation) => {
                                if let Some(deadline) = this.deadline {
                                    this.port.expire_at(correlation.0, deadline);
                                }
                                this.phase = AveragePhase::Waiting(correlation);
                            }
                            Err(::ridl_rt::port::SendError::Busy) => {
                                this.phase = AveragePhase::Unsent(__arg);
                                return ::core::task::Poll::Pending;
                            }
                            Err(error) => {
                                return ::core::task::Poll::Ready(
                                    Err(::ridl_rt::error::ClientError::Send(error)),
                                );
                            }
                        }
                    }
                    AveragePhase::Waiting(correlation) => {
                        this.port
                            .wake_on(
                                ::ridl_rt::port::Interest::Outcome(correlation.0),
                                cx.waker(),
                            );
                        let outcome = match poll_average_reply(
                            &mut *this.port,
                            correlation,
                        ) {
                            Ok(Some(outcome)) => {
                                outcome.map_err(::ridl_rt::error::ClientError::Call)
                            }
                            Err(error) => Err(::ridl_rt::error::ClientError::Read(error)),
                            Ok(None) => {
                                this.phase = AveragePhase::Waiting(correlation);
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
    > ::core::ops::Drop for AverageCall<'_, P> {
        fn drop(&mut self) {
            if let AveragePhase::Waiting(correlation) = &self.phase {
                self.port.forget(correlation.0);
            }
        }
    }
    ///The future of `ridl_rt::face::Events::next_event` on the `Client` of service `Panel`. Each poll registers its interest in the interface's events, reads the queue once, and returns: an occurrence resolves it, and a read failure resolves it with that failure. It can be polled again after it resolved, for the next occurrence.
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
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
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
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = level;
        <super::PanelSetLevel as ::ridl_rt::contract::Command>::require(__arg)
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
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        port.ack(correlation.0)
    }
    pub(crate) fn send_average<P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller>(
        __port: &mut P,
        __iface: ::ridl_rt::contract::InterfaceNo,
        window: &super::Window,
    ) -> ::core::result::Result<AverageCorrelation, ::ridl_rt::port::SendError>
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let __arg = window;
        <super::PanelAverage as ::ridl_rt::contract::Query>::require(__arg)
            .map_err(|()| {
                ::ridl_rt::port::SendError::Contract(
                    ::ridl_rt::error::Contract::PreconditionFailed,
                )
            })?;
        let mut __buf = <super::Window as ::ridl_rt::payload::Payload<
            P::Encoding,
        >>::BUFFER;
        let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
            &mut __buf,
        );
        let bytes = match ::ridl_rt::payload::Ref::<
            super::Window,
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
                    "encoding `Window` needs {} bytes and the argument buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                    needed, available
                )
            }
            Err(_) => unreachable!("encoding `Window` failed"),
        };
        __port
            .query(
                __iface,
                ::ridl_rt::contract::Ordinal(4u32),
                bytes,
                ::core::option::Option::None,
            )
            .map(AverageCorrelation)
    }
    pub(crate) fn poll_average_reply<
        P: ::ridl_rt::port::Encoded + ::ridl_rt::port::Caller,
    >(
        port: &mut P,
        correlation: AverageCorrelation,
    ) -> ::core::result::Result<
        ::core::option::Option<
            ::core::result::Result<super::Average, ::ridl_rt::error::CallError>,
        >,
        ::ridl_rt::port::ReadError,
    >
    where
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let mut __buf = <super::Average as ::ridl_rt::payload::Payload<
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
                            super::Average,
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
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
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
        if occurrence.iface != iface {
            return Err(
                ::ridl_rt::port::ReadError::Contract(
                    ::ridl_rt::error::Contract::UnknownInteraction,
                ),
            );
        }
        <super::Panel as __ridl_face::__RidlFace<
            P::Encoding,
        >>::decode_event(&occurrence, &buf[..occurrence.len])
            .map(Some)
    }
    ///Stages the invalid state of one signal of service `Panel`: one method per signal, implemented by `Publisher`. A trait rather than inherent methods so that a member of the interface may be named `invalidate<Signal>`; `prelude` brings it into scope anonymously.
    pub trait Invalidate {
        ///Stages the invalid state for signal `level`, with `Cause::Declared`. It is published by `commit`.
        fn invalidate_level(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError>;
    }
    ///The provider face of service `Panel`'s signals and events. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `commit` is `ridl_rt::face::Publish`'s and `invalidate_<signal>` is this module's `Invalidate`'s, all in scope through `prelude`.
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
        super::Panel: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<W::Encoding>,
    {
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
        ///Raises one occurrence of event `tripped`.
        ///
        /// # Rules
        ///
        /// - interval 100000 ..= 1000000 us
        pub fn tripped(
            &mut self,
            value: super::Warning,
        ) -> ::core::result::Result<(), ::ridl_rt::port::RaiseError> {
            let mut __buf = <super::Warning as ::ridl_rt::payload::Payload<
                W::Encoding,
            >>::BUFFER;
            let buf: &mut [::core::primitive::u8] = ::core::convert::AsMut::as_mut(
                &mut __buf,
            );
            let bytes = match ::ridl_rt::payload::Ref::<
                super::Warning,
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
                        "encoding `Warning` needs {} bytes and the payload buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                        needed, available
                    )
                }
                Err(_) => unreachable!("encoding `Warning` failed"),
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
        super::Panel: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<W::Encoding>,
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
                port,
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
        super::Warning: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<W::Encoding>,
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
        super::Warning: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<W::Encoding>,
    {}
    impl<
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
    > ::ridl_rt::face::Publish for Publisher<W>
    where
        super::Panel: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        /// Publishes the staged signal changes: every change staged
        /// through this publisher and through each of its views when
        /// this is the publisher of its interface, and only the
        /// changes staged under this instance's interface number
        /// when this is the view of one instance.
        fn commit(&mut self) {
            if self.iface == <super::Panel as ::ridl_rt::contract::Interface>::NUMBER {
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
        super::Panel: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        fn invalidate_level(
            &mut self,
        ) -> ::core::result::Result<(), ::ridl_rt::port::WriteError> {
            self.port.invalidate(self.iface, ::ridl_rt::contract::Ordinal(1u32))
        }
    }
    /// What an application implements to serve service `Panel`'s calls.
    ///
    /// An argument is taken by reference because `serve` reads it again when it evaluates a query's `ensure` clauses.
    pub trait Provider {
        ///Serves command `setLevel`. It returns nothing: a command has no failure the application reports (ridl §6.1). Arguments that break their typl constraints or the `require` clauses never reach it.
        ///
        /// # Rules
        ///
        /// - response within 1000000 us
        ///
        /// # Parameters
        ///
        /// - `level`
        ///   - range 0 ..= 100
        fn set_level(&mut self, level: &super::Level);
        ///Serves query `average`. A reply that breaks an `ensure` clause is discarded by `serve`, which settles `ContractBroken` instead.
        ///
        /// # Rules
        ///
        /// - response within 3000000 us
        ///
        /// # Parameters
        ///
        /// - `window`
        ///   - range 0 ..= 100000
        fn average(&mut self, window: &super::Window) -> super::Average;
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
        super::Warning: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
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
                        != <super::Panel as ::ridl_rt::contract::Interface>::NUMBER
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
                        <super::Panel as __ridl_face::__RidlFace<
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
    /// Serves service `Panel`'s commands and queries with `p`, over the handler port `h`, and returns the future that does the serving. `Handler::serve` is called with the interface's command and query ordinals when this function runs; a refusal is a future that is ready with `ProviderError::Serve`. Each poll of the future registers its interest in the interface's claims, then takes and settles the claims the handler has, at most 32 in one poll, so that one poll does not hold a single-threaded executor while callers keep sending. A poll that took 32 claims wakes the future's waker and is `Pending`, so the executor polls it again after other tasks have run; a poll that found no claim left before 32 is `Pending` without waking it. Under `ridl_rt::task::noop_waker` that wake is discarded, so a frame loop that polls the future once per frame settles at most 32 claims per frame; a frame loop that polls with `ridl_rt::task::flag_waker` polls again while its flag was set, up to the loop's own limit of polls per frame. The future resolves only when the handler port fails, to `ProviderError::Claim`; every claim settled before the failure stays settled. `h` is held by value and `p` by `&mut` until the future is dropped.
    ///
    /// # Panics
    ///
    /// Panics when `h` is attached to a catalog other than the one this face was generated from, that is, when the package name or the catalog hash differs (ADR-0023 decision 8); the comparison is made once, before `Handler::serve` is called. A program that must not panic makes the same comparison first, `h.catalog() == <Panel as ridl_rt::contract::Interface>::CATALOG` with `ridl_rt::port::Attached` in scope, where `Panel` is the interface's descriptor type, declared beside this interface's module, and handles a mismatch its own way.
    #[track_caller]
    pub fn serve<H, P>(mut h: H, p: &mut P) -> Serve<'_, H, P>
    where
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
        super::Panel: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
    {
        check_catalog(::ridl_rt::port::Attached::catalog(&h));
        let state = match h
            .serve(
                <super::Panel as ::ridl_rt::contract::Interface>::NUMBER,
                &[::ridl_rt::contract::Ordinal(3u32), ::ridl_rt::contract::Ordinal(4u32)],
            )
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
    ///The future `serve` returns over service `Panel`. It holds the handler, the provider, and the claim buffer of `<Panel as Sizes<H::Encoding>>::MAX_BUFFER_SIZE` bytes, in the encoding the handler port carries. It never resolves to `Ok`, and polling it again after it resolved panics.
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
        super::Warning: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
    {}
    impl<
        H: ::ridl_rt::port::Encoded + ::ridl_rt::port::Handler
            + ::ridl_rt::port::Wakeable,
        P: Provider,
    > ::core::future::Future for Serve<'_, H, P>
    where
        super::Panel: ::ridl_rt::contract::Sizes<H::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
        super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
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
    impl<E: ::ridl_rt::encoding::Encoding> __ridl_face::__RidlFace<E> for super::Panel
    where
        super::Panel: ::ridl_rt::contract::Sizes<E>,
        super::Level: ::ridl_rt::payload::Payload<E>,
        super::Warning: ::ridl_rt::payload::Payload<E>,
        super::Window: ::ridl_rt::payload::Payload<E>,
        super::Average: ::ridl_rt::payload::Payload<E>,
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
                        Event::Tripped(::ridl_rt::sample::Occurrence {
                            payload: match ::ridl_rt::payload::Ref::<
                                super::Warning,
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
                            match <super::PanelSetLevel as ::ridl_rt::contract::Command>::require(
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
                        super::Window,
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
                            match <super::PanelAverage as ::ridl_rt::contract::Query>::require(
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
                                    let reply = Provider::average(&mut *p, &__arg);
                                    match <super::PanelAverage as ::ridl_rt::contract::Query>::ensure(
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
                                                super::Average,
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
                                                        "encoding `Average` needs {} bytes and the dispatch buffer has {}; a legal value cannot exceed the `MAX_SIZE` of its `Payload` in the port's encoding, so the value breaks a constraint the encoder does not check or its `Payload` implementation does not honor `MAX_SIZE`",
                                                        needed, available
                                                    )
                                                }
                                                Err(_) => unreachable!("encoding `Average` failed"),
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
    ///The traits a consumer of service `Panel`'s face needs in scope. Glob-import this module, `use <this interface's module>::prelude::*;`, and every method of those traits — `new`, `next_event`, `subscribe_<event>`, `commit`, `invalidate_<signal>`, `with_timeout`, `set_timeout` — is called as an inherent method would be. Only the `ridl-rt` traits are re-exported by name; this module's own traits are re-exported as `_`, so the preludes of two interfaces can share one scope.
    pub mod prelude {
        pub use ::ridl_rt::face::Bind;
        pub use ::ridl_rt::face::Events;
        pub use super::Subscribe as _;
        pub use ::ridl_rt::face::Publish;
        pub use super::Invalidate as _;
        #[cfg(feature = "std")]
        pub use ::ridl_rt::face::Timeout;
    }
    ///The blocking face of service `Panel`, under the crate's `std` feature: `Client`, and `serve` when the interface declares a command or a query, as `ridl_rt::task::block_on` over the async face's futures, each bounded by a timeout. What a call does is the future's; this module adds the thread's wait and the timeout.
    #[cfg(feature = "std")]
    pub mod blocking {
        fn __deadline_after(
            timeout: ::core::option::Option<::std::time::Duration>,
        ) -> ::core::option::Option<::std::time::Instant> {
            timeout.and_then(|timeout| ::std::time::Instant::now().checked_add(timeout))
        }
        ///The blocking consumer face of service `Panel`: the async `Client` with a timeout, over the same ports. Every call is `ridl_rt::task::block_on` over the async call's future, so a call parks the calling thread until its outcome or this client's timeout. The port measures the bound of a sent call and ends the call with the expired outcome when it decides that the call is lost; a runtime that also wakes the waiter then ends a blocking call with no client timeout. `ridl-loopback` expires a call only when it is read and wakes nobody when its clock is advanced, so over it a call that no provider serves returns only at this client's timeout. The timeout is `None` until `with_timeout` or `set_timeout` sets it, and with none a call returns only with its outcome, or with the expired outcome of a port that decides the call is lost and wakes the waiter. Its member methods are inherent; `new` is `ridl_rt::face::Bind`'s, `with_timeout` and `set_timeout` are `ridl_rt::face::Timeout`'s, `next_event` is `ridl_rt::face::Events`'s and `subscribe_<event>` is the parent module's `Subscribe`'s, all in scope through the parent module's `prelude`.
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
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        {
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
            ///Sends command `setLevel` and waits for its outcome, as `block_on` over `Client::set_level`. At this client's timeout a call that was never sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, and one that was sent is `Transport::Undelivered`, which this client answers because its timeout ended the wait; the port may expire the call earlier, at the member's bound. Either way nothing is left waiting at the port.
            ///
            /// # Rules
            ///
            /// - response within 1000000 us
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
            ///Sends query `average` and waits for its outcome, as `block_on` over `Client::average`. At this client's timeout a call that was never sent, because no slot was free, is `ClientError::Send(SendError::Busy)`, and one that was sent is `Transport::Timeout`, which this client answers because its timeout ended the wait; the port may expire the call earlier, at the member's bound. Either way nothing is left waiting at the port.
            ///
            /// # Rules
            ///
            /// - response within 3000000 us
            ///
            /// # Parameters
            ///
            /// - `window`
            ///   - range 0 ..= 100000
            pub fn average(
                &mut self,
                window: super::super::Window,
            ) -> ::core::result::Result<
                super::super::Average,
                ::ridl_rt::error::ClientError,
            > {
                let __deadline = __deadline_after(self.timeout);
                let mut __call = super::Client::average(&mut self.inner, window);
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
            super::super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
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
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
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
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        {}
        impl<
            P: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalReader
                + ::ridl_rt::port::EventSource + ::ridl_rt::port::Caller
                + ::ridl_rt::port::Clock + ::ridl_rt::port::Wakeable,
        > ::ridl_rt::face::Timeout for Client<P>
        where
            super::super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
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
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            type Next<'a> = ::core::result::Result<
                ::core::option::Option<super::Event>,
                ::ridl_rt::port::ReadError,
            >
            where
                Self: 'a;
            ///Waits for the next occurrence of any subscribed event of service `Panel` and returns it, routed to its variant by ordinal, or `Ok(None)` when this client's timeout passes first. With no timeout it returns only with an occurrence or a read failure. It is `block_on` over the async client's `ridl_rt::face::Events::next_event`.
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
            super::super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
            super::super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<P::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<P::Encoding>,
        {
            ///Starts delivery of event `tripped`, as the async client's `Subscribe::subscribe_tripped` does.
            ///
            /// # Rules
            ///
            /// - interval 100000 ..= 1000000 us
            fn subscribe_tripped(
                &mut self,
            ) -> ::core::result::Result<(), ::ridl_rt::port::SubscribeError> {
                super::Subscribe::subscribe_tripped(&mut self.inner)
            }
        }
        /// Serves service `Panel`'s commands and queries with `p`, over the handler port `h`, on the calling thread, until the handler port fails or `timeout` passes: it is `block_on` over `serve`. A failure is returned as `serve`'s future resolves to it; the timeout is `Ok(())`, so a loop that also does other work can call this repeatedly. With `None` it returns only on a failure. `h` is dropped when this returns.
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
            super::super::Warning: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Window: ::ridl_rt::payload::Payload<H::Encoding>,
            super::super::Average: ::ridl_rt::payload::Payload<H::Encoding>,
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
