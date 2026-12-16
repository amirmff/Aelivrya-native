import io

path = r"C:\Users\Parnas\Documents\Aelivrya-native\src\core\ics.rs"
text = io.open(path, encoding="utf-8").read()


def sub(old, new):
    global text
    if old not in text:
        raise SystemExit("anchor missing: " + old[:70])
    text = text.replace(old, new, 1)


# flags are already DISPATCH_FLAGS constants
text = text.replace("DISPATCH_PROPERTYGET\n        .into_flags()", "DISPATCH_PROPERTYGET")
text = text.replace("DISPATCH_METHOD.into_flags()", "DISPATCH_METHOD")
text = text.replace("DISPATCH_PROPERTYGET.into_flags()", "DISPATCH_PROPERTYGET")

# the enumerator owns one reference; VariantClear releases it, so don't release here too
sub(
    """    ((*vtable).release)(pointer);
    out
}""",
    """    out
}""",
)

# enumerator is an IEnumVARIANT, not an IDispatch: read its pointer straight from the VARIANT
sub(
    """pub fn connections() -> Result<Vec<Connection>, String> {
    let manager = manager()?;
    let mut result = invoke(&manager, "EnumEveryConnection", &mut [], DISPATCH_PROPERTYGET)?;
    let enumeration = result_dispatch(&result);
    let mut raw = VARIANT::default();
    unsafe {
        raw.Anonymous.Anonymous.vt = VT_UNKNOWN;
        raw.Anonymous.Anonymous.Anonymous.punkVal = enumeration
            .as_ref()
            .map(|object| object.as_raw())
            .unwrap_or(std::ptr::null_mut());
    }

    // The enumeration is itself returned as a VARIANT payload; walk it while it is alive.
    let mut out = Vec::new();
    if let Some(enumeration) = enumeration {
        let pointer = enumeration.as_raw();
        for dispatch in unsafe { enumerate(pointer) } {
            let name = get_string(&dispatch, "Name").unwrap_or_default();
            out.push(Connection { name, dispatch });
        }
    }
    unsafe { let _ = VariantClear(&mut result); }
    let _ = raw;
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}""",
    """pub fn connections() -> Result<Vec<Connection>, String> {
    let manager = manager()?;
    let mut result = invoke(&manager, "EnumEveryConnection", &mut [], DISPATCH_PROPERTYGET)?;

    let mut out = Vec::new();
    unsafe {
        let kind = result.Anonymous.Anonymous.vt;
        if kind == VT_UNKNOWN || kind == VT_DISPATCH {
            let pointer = result.Anonymous.Anonymous.Anonymous.punkVal;
            for dispatch in enumerate(pointer) {
                let name = get_string(&dispatch, "Name").unwrap_or_default();
                out.push(Connection { name, dispatch });
            }
        }
        // Releases the enumerator reference the VARIANT holds.
        let _ = VariantClear(&mut result);
    }

    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}""",
)

# unused import
text = text.replace("VARIANT, VT_BOOL, VT_DISPATCH,\n    VT_I4, VT_UNKNOWN,", "VARIANT, VT_DISPATCH, VT_I4, VT_UNKNOWN,")

io.open(path, "w", encoding="utf-8", newline="\n").write(text)
print("ics.rs corrected")
