//! The little that is needed of Java's Native Interface: arrays of bytes.
use core::ffi::c_void;

/// The numbers of functions in the table, as the specification counts them.
const GET_ARRAY_LENGTH: usize = 171;
const NEW_BYTE_ARRAY: usize = 176;
const GET_BYTE_ARRAY_REGION: usize = 200;
const SET_BYTE_ARRAY_REGION: usize = 208;

type Env = *mut *const [*const c_void; 233];
type Object = *mut c_void;

unsafe fn function<F: Copy>(env: Env, number: usize) -> F {
    const { assert!(size_of::<F>() == size_of::<*const c_void>()) };
    core::mem::transmute_copy(&(**env)[number])
}

/// `Native.call(what, given)`. Null, with an exception that Java has made, if there is no memory for the answer.
#[unsafe(no_mangle)]
unsafe extern "system" fn Java_io_github_nyulb_furl_Native_call(
    env: Env, _class: Object, what: i32, given: Object,
) -> Object {
    let length: unsafe extern "system" fn(Env, Object) -> i32 = function(env, GET_ARRAY_LENGTH);
    let new: unsafe extern "system" fn(Env, i32) -> Object = function(env, NEW_BYTE_ARRAY);
    let get: unsafe extern "system" fn(Env, Object, i32, i32, *mut u8) = function(env, GET_BYTE_ARRAY_REGION);
    let set: unsafe extern "system" fn(Env, Object, i32, i32, *const u8) = function(env, SET_BYTE_ARRAY_REGION);
    let mut bytes = vec![0; length(env, given) as usize];
    get(env, given, 0, bytes.len() as i32, bytes.as_mut_ptr());
    let answer = super::answer_to(what as u32, &bytes);
    let Ok(n) = i32::try_from(answer.len()) else { return core::ptr::null_mut() };
    let out = new(env, n);
    if !out.is_null() {
        set(env, out, 0, n, answer.as_ptr());
    }
    out
}
