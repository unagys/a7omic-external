(module
  (global $key_0 (mut i64) (i64.const 0))
  (global $key_1 (mut i64) (i64.const 0))
  (global $key_2 (mut i64) (i64.const 0))
  (global $key_3 (mut i64) (i64.const 0))
  (global $bound (mut i32) (i32.const 0))

  (func (export "a7mc_bind")
    (param $key_0 i64)
    (param $key_1 i64)
    (param $key_2 i64)
    (param $key_3 i64)
    (result i64)
    local.get $key_0
    global.set $key_0
    local.get $key_1
    global.set $key_1
    local.get $key_2
    global.set $key_2
    local.get $key_3
    global.set $key_3
    i32.const 1
    global.set $bound
    local.get $key_0
    local.get $key_1
    i64.const 13
    i64.rotl
    i64.xor
    local.get $key_2
    i64.const 31
    i64.rotl
    i64.xor
    local.get $key_3
    i64.const 17
    i64.rotr
    i64.xor
    i64.const 1
    i64.or)

  (func (export "a7mc_clear")
    i64.const 0
    global.set $key_0
    i64.const 0
    global.set $key_1
    i64.const 0
    global.set $key_2
    i64.const 0
    global.set $key_3
    i32.const 0
    global.set $bound)

  (func (export "a7mc_authorize")
    (param $capability i32)
    (param $generation i64)
    (param $sequence i64)
    (param $epoch i64)
    (result i64)
    global.get $bound
    i32.eqz
    if (result i64)
      i64.const 0
    else
    local.get $capability
    i32.const 1
    i32.lt_u
    if (result i64)
      i64.const 0
    else
      local.get $capability
      i32.const 2
      i32.gt_u
      if (result i64)
        i64.const 0
      else
        local.get $generation
        i64.const 17
        i64.rotl
        local.get $sequence
        i64.const 29
        i64.rotr
        i64.xor
        local.get $epoch
        i64.xor
        global.get $key_0
        i64.xor
        global.get $key_1
        i64.const 11
        i64.rotl
        i64.xor
        global.get $key_2
        i64.const 23
        i64.rotr
        i64.xor
        global.get $key_3
        i64.xor
        local.get $capability
        i64.extend_i32_u
        i64.const 4354685564936845355
        i64.mul
        i64.xor
        i64.const 4708316460051849797
        i64.xor
        i64.const 1
        i64.or
      end
    end
    end))
