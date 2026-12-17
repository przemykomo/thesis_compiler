#[cfg(test)]
mod tests {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };

    use crate::{compile, diagnostics::Diagnostic};

    pub fn compile_and_link(
        object_file: &str,
        exec_file: &str,
        source: &str,
    ) -> Result<(), Vec<Diagnostic>> {
        compile(object_file, source, 0, false)?;
        Command::new("cc")
            .args([object_file, "-o", exec_file])
            .status()
            .expect("Couldn't link the executable.");
        Ok(())
    }

    #[test]
    fn empty() {
        compile_and_link(
            "out.o",
            "out",
            r#"

            fn main() -> i32 {
                return 0;
            }
        "#,
        )
        .unwrap();

        let status = Command::new("./out").status().unwrap().code().unwrap();
        assert_eq!(status, 0);
    }

    #[test]
    fn string_lit() {
        compile_and_link(
            "out1.o",
            "out1",
            r#"
            fn printf(format: *char, ...) -> i32;
            fn main() -> i32 {
                printf("Hello world\r\n\t\"\'\\");
                return 0;
            }
        "#,
        )
        .unwrap();

        let status = Command::new("./out1").output().unwrap();
        assert_eq!(
            str::from_utf8(&status.stdout).unwrap(),
            "Hello world\r\n\t\"\'\\"
        );
    }

    #[test]
    fn int() {
        compile_and_link(
            "out2.o",
            "out2",
            r#"
            fn main() -> i32 {
                let a = 15;
                let b = 8 + a;
                return a * 3 - b;
            }
        "#,
        )
        .unwrap();

        let status = Command::new("./out2").status().unwrap().code().unwrap();
        assert_eq!(status, 22);
    }

    #[test]
    fn invalid_parse() {
        assert!(
            compile(
                "out3.o",
                r#"
            fn main() -> i32 {
                let b
                return 0;
            }
        "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_var() {
        assert!(
            compile(
                "out4.o",
                r#"
            fn main() -> i32 {
                let b = 5;
                return a * 3 - b;
            }
        "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn var_out_of_scope() {
        assert!(
            compile(
                "out5.o",
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                if false {
                    let a = 5;
                }

                printf("%d\n", a);

                return 0;
            }
        "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_type() {
        assert!(
            compile(
                "out6.o",
                r#"
            fn main() -> i32 {
                let a = 3.14;
                return a;
            }
        "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_fn() {
        assert!(
            compile(
                "out7.o",
                r#"
            fn main() -> i32 {
                hello();
                return 0;
            }
        "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_fn_args() {
        assert!(
            compile(
                "out8.o",
                r#"
            fn hello(a: i32);
            fn main() -> i32 {
                hello();
                return 0;
            }
        "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn interop() {
        compile(
            "out9.o",
            r#"
            struct Small {
                a: i32,
                b: i32
            }

            struct Large {
                a: i32,
                b: f32,
                c: i64,
                d: i64
            }
            fn process(s: Small, a: i32) -> Large;
            fn printf(format: *char, ...) -> i32;
            fn main() -> i32 {
                let l = process(Small {a: 1, b: 2}, 3);
                printf("%d, %.2f, %d, %d", l.a, l.b, l.c, l.d);
                return 0;
            }
        "#,
            0,
            false,
        )
        .unwrap();

        let mut cc = Command::new("cc")
            .args(["-o", "/tmp/c9.o", "-xc", "-c", "-"])
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        cc.stdin
            .take()
            .unwrap()
            .write_all(
                r#"
                #include <stdint.h>
                struct Small {
                  int32_t a;
                  int32_t b;
                };

                struct Large {
                  int32_t a;
                  float b;
                  int64_t c;
                  int64_t d;
                };

                struct Large process(struct Small s, int32_t a) {
                  return (struct Large){.a = s.a, .b = 3.14, .c = s.b, .d = a};
                }
                "#
                .as_bytes(),
            )
            .unwrap();
        cc.wait().unwrap();

        Command::new("cc")
            .args(["out9.o", "/tmp/c9.o", "-o", "out9"])
            .status()
            .expect("Couldn't link the executable.");

        let status = Command::new("./out9").output().unwrap();
        assert_eq!(str::from_utf8(&status.stdout).unwrap(), "1, 3.14, 2, 3",);
    }

    #[test]
    fn interop2() {
        compile(
            "out10.o",
            r#"
            struct Small {
                a: i32,
                b: i32
            }

            struct Large {
                a: i32,
                b: f32,
                c: i64,
                d: i64
            }
            fn process(s: Small, a: i32) -> Large {
                return Large {
                    a: s.a,
                    b: 3.14,
                    c: s.b as i64,
                    d: a as i64
                };
            }
        "#,
            0,
            false,
        )
        .unwrap();

        let mut cc = Command::new("cc")
            .args(["-o", "/tmp/c10.o", "-xc", "-c", "-"])
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        cc.stdin
            .take()
            .unwrap()
            .write_all(
                r#"
                #include <stdint.h>
                #include <stdio.h>
                struct Small {
                  int32_t a;
                  int32_t b;
                };

                struct Large {
                  int32_t a;
                  float b;
                  int64_t c;
                  int64_t d;
                };

                struct Large process(struct Small s, int32_t a);
                int main() {
                    struct Large l = process((struct Small) {.a = 1, .b = 2}, 3);
                    printf("%d, %.2f, %d, %d", l.a, l.b, l.c, l.d);
                    return 0;
                }
                "#
                .as_bytes(),
            )
            .unwrap();
        cc.wait().unwrap();

        Command::new("cc")
            .args(["out10.o", "/tmp/c10.o", "-o", "out10"])
            .status()
            .expect("Couldn't link the executable.");

        let status = Command::new("./out10").output().unwrap();
        assert_eq!(str::from_utf8(&status.stdout).unwrap(), "1, 3.14, 2, 3",);
    }

    #[test]
    fn arrays() {
        compile_and_link(
            "out12.o",
            "out12",
            r#"
                fn printf(format: *char, ...) -> i32;
                fn strcpy(dst: *char, src: *char) -> *char;

                fn func(a: [i32; 3]) -> [i32; 3] {
                    a[0] = 0;
                    printf("%d, %d, %d\n", a[0], a[1], a[2]);
                    return a;
                }

                fn main() -> i32 {
                    let a: [i32; 3] = [1, 2, 3];
                    let b = func(a);
                    printf("%d, %d, %d\n", a[0], a[1], a[2]);
                    printf("%d, %d, %d\n", b[0], b[1], b[2]);

                    let str: [char; 16];
                    strcpy(&str as *char, "Hello!");
                    printf("%s\n", &str);
                    return 0;
                }
        "#,
        )
        .unwrap();

        let status = Command::new("./out12").output().unwrap();
        assert_eq!(
            str::from_utf8(&status.stdout).unwrap(),
            "0, 2, 3\n1, 2, 3\n0, 2, 3\nHello!\n"
        );
    }

    #[test]
    fn globals() {
        compile(
            "out13.o",
            r#"
            let global: i32;
            fn process();
            fn printf(format: *char, ...) -> i32;
            fn main() -> i32 {
                process();
                printf("%d", global);
                return 0;
            }
        "#,
            0,
            false,
        )
        .unwrap();

        let mut cc = Command::new("cc")
            .args(["-o", "/tmp/c13.o", "-xc", "-c", "-"])
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        cc.stdin
            .take()
            .unwrap()
            .write_all(
                r#"
                #include <stdint.h>
                extern int32_t global;

                void process() {
                    global = 32;
                }
                "#
                .as_bytes(),
            )
            .unwrap();
        cc.wait().unwrap();

        Command::new("cc")
            .args(["out13.o", "/tmp/c13.o", "-o", "out13"])
            .status()
            .expect("Couldn't link the executable.");

        let status = Command::new("./out13").output().unwrap();
        assert_eq!(str::from_utf8(&status.stdout).unwrap(), "32",);
    }

    #[test]
    fn globals2() {
        compile(
            "out14.o",
            r#"
            extern global: i32;
            fn printf(format: *char, ...) -> i32;
            fn main() -> i32 {
                printf("%d", global);
                return 0;
            }
        "#,
            0,
            false,
        )
        .unwrap();

        let mut cc = Command::new("cc")
            .args(["-o", "/tmp/c14.o", "-xc", "-c", "-"])
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        cc.stdin
            .take()
            .unwrap()
            .write_all(
                r#"
                #include <stdint.h>
                int32_t global = 32;
                "#
                .as_bytes(),
            )
            .unwrap();
        cc.wait().unwrap();

        Command::new("cc")
            .args(["out14.o", "/tmp/c14.o", "-o", "out14"])
            .status()
            .expect("Couldn't link the executable.");

        let status = Command::new("./out14").output().unwrap();
        assert_eq!(str::from_utf8(&status.stdout).unwrap(), "32",);
    }

    // The following tests have been generated by an LLM

    use std::str;

    fn run_program(source: &str) -> String {
        let dir = tempfile::tempdir().unwrap();

        let object_path = dir.path().join("test.o");
        let executable_path = dir.path().join("test");

        compile_and_link(
            object_path.to_str().unwrap(),
            executable_path.to_str().unwrap(),
            source,
        )
        .unwrap();

        let output = Command::new(&executable_path)
            .output()
            .expect("Failed to execute compiled program");

        assert!(
            output.status.success(),
            "Program exited with status: {:?}",
            output.status
        );

        String::from_utf8(output.stdout).unwrap()
    }

    #[test]
    fn integer_literals() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                printf("%d %d %d %d", 0, 1, 42, 123456);
                return 0;
            }
        "#
            ),
            "0 1 42 123456"
        );
    }

    #[test]
    fn boolean_literals() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                printf("%d %d", true, false);
                return 0;
            }
        "#
            ),
            "1 0"
        );
    }

    #[test]
    fn character_literals() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                printf("%c %c", 'A', 'Z');
                return 0;
            }
        "#
            ),
            "A Z"
        );
    }

    #[test]
    fn arithmetic_operators() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let a: i32 = 20;
                let b: i32 = 6;

                printf("%d %d %d %d %d",
                    a + b,
                    a - b,
                    a * b,
                    a / b,
                    a % b
                );

                return 0;
            }
        "#
            ),
            "26 14 120 3 2"
        );
    }

    #[test]
    fn unary_operators() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let a: i32 = 5;
                let b: bool = true;

                printf("%d %d %d", -a, !b, !false);
                return 0;
            }
        "#
            ),
            "-5 0 1"
        );
    }

    #[test]
    fn operator_precedence() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                printf("%d %d %d",
                    2 + 3 * 4,
                    (2 + 3) * 4,
                    20 - 6 / 2
                );

                return 0;
            }
        "#
            ),
            "14 20 17"
        );
    }

    #[test]
    fn comparison_operators() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let a: i32 = 5;
                let b: i32 = 10;

                printf("%d %d %d %d %d %d",
                    a == b,
                    a != b,
                    a < b,
                    a > b,
                    a <= b,
                    a >= b
                );

                return 0;
            }
        "#
            ),
            "0 1 1 0 1 0"
        );
    }

    #[test]
    fn logical_operators() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                printf("%d %d %d %d",
                    true && true,
                    true && false,
                    true || false,
                    false || false
                );

                return 0;
            }
        "#
            ),
            "1 0 1 0"
        );
    }

    #[test]
    fn compound_assignments() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let a: i32 = 10;

                a += 5;
                a -= 3;
                a *= 2;
                a /= 4;
                a %= 3;

                printf("%d", a);
                return 0;
            }
        "#
            ),
            "0"
        );
    }

    #[test]
    fn if_else() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let x: i32 = 10;

                if x > 5 {
                    printf("greater");
                } else {
                    printf("smaller");
                }

                return 0;
            }
        "#
            ),
            "greater"
        );
    }

    #[test]
    fn else_if() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let x: i32 = 2;

                if x == 1 {
                    printf("one");
                } else if x == 2 {
                    printf("two");
                } else {
                    printf("other");
                }

                return 0;
            }
        "#
            ),
            "two"
        );
    }

    #[test]
    fn while_loop() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let i: i32 = 0;

                while i < 5 {
                    printf("%d ", i);
                    i += 1;
                }

                return 0;
            }
        "#
            ),
            "0 1 2 3 4 "
        );
    }

    #[test]
    fn break_statement() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let i: i32 = 0;

                while true {
                    if i == 3 {
                        break;
                    }

                    i += 1;
                }

                printf("%d", i);
                return 0;
            }
        "#
            ),
            "3"
        );
    }

    #[test]
    fn continue_statement() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let i: i32 = 0;
                let sum: i32 = 0;

                while i < 6 {
                    i += 1;

                    if i % 2 == 0 {
                        continue;
                    }

                    sum += i;
                }

                printf("%d", sum);
                return 0;
            }
        "#
            ),
            "9"
        );
    }

    #[test]
    fn nested_loops() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let i: i32 = 0;
                let sum: i32 = 0;

                while i < 3 {
                    let j: i32 = 0;

                    while j < 3 {
                        sum += 1;
                        j += 1;
                    }

                    i += 1;
                }

                printf("%d", sum);
                return 0;
            }
        "#
            ),
            "9"
        );
    }

    #[test]
    fn function_call() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn add(a: i32, b: i32) -> i32 {
                return a + b;
            }

            fn main() -> i32 {
                printf("%d", add(10, 20));
                return 0;
            }
        "#
            ),
            "30"
        );
    }

    #[test]
    fn void_function() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn print_value(x: i32) {
                printf("%d", x);
                return;
            }

            fn main() -> i32 {
                print_value(42);
                return 0;
            }
        "#
            ),
            "42"
        );
    }

    #[test]
    fn recursive_function() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn factorial(n: i32) -> i32 {
                if n <= 1 {
                    return 1;
                }

                return n * factorial(n - 1);
            }

            fn main() -> i32 {
                printf("%d", factorial(5));
                return 0;
            }
        "#
            ),
            "120"
        );
    }

    #[test]
    fn early_return() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn test(x: i32) -> i32 {
                if x > 0 {
                    return 1;
                }

                return 2;
            }

            fn main() -> i32 {
                printf("%d %d", test(5), test(-5));
                return 0;
            }
        "#
            ),
            "1 2"
        );
    }

    #[test]
    fn variadic_function() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                printf("%d %d %d", 1, 2, 3);
                return 0;
            }
        "#
            ),
            "1 2 3"
        );
    }

    #[test]
    fn array_initialization_and_indexing() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let arr: [i32; 3] = [10, 20, 30];

                printf("%d %d %d",
                    arr[0],
                    arr[1],
                    arr[2]
                );

                return 0;
            }
        "#
            ),
            "10 20 30"
        );
    }

    #[test]
    fn array_modification() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let arr: [i32; 3] = [1, 2, 3];

                arr[1] = 42;

                printf("%d %d %d",
                    arr[0],
                    arr[1],
                    arr[2]
                );

                return 0;
            }
        "#
            ),
            "1 42 3"
        );
    }

    #[test]
    fn struct_initialization_and_field_access() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            struct Point {
                x: i32,
                y: i32
            }

            fn main() -> i32 {
                let p: Point = Point {
                    x: 10,
                    y: 20
                };

                printf("%d %d", p.x, p.y);
                return 0;
            }
        "#
            ),
            "10 20"
        );
    }

    #[test]
    fn struct_field_modification() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            struct Point {
                x: i32,
                y: i32
            }

            fn main() -> i32 {
                let p: Point = Point {
                    x: 1,
                    y: 2
                };

                p.x = 100;

                printf("%d %d", p.x, p.y);
                return 0;
            }
        "#
            ),
            "100 2"
        );
    }

    #[test]
    fn union_initialization_and_field_access() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            union Number {
                integer: i32,
                floating: f32
            }

            fn main() -> i32 {
                let n: Number = Number {
                    integer: 42
                };

                printf("%d", n.integer);
                return 0;
            }
        "#
            ),
            "42"
        );
    }

    #[test]
    fn pointer_dereference() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let x: i32 = 42;
                let p: *i32 = &x;

                printf("%d", *p);
                return 0;
            }
        "#
            ),
            "42"
        );
    }

    #[test]
    fn pointer_modification() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let x: i32 = 10;
                let p: *i32 = &x;

                *p = 99;

                printf("%d", x);
                return 0;
            }
        "#
            ),
            "99"
        );
    }

    #[test]
    fn pointer_to_struct_field() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            struct Point {
                x: i32,
                y: i32
            }

            fn main() -> i32 {
                let p: Point = Point {
                    x: 10,
                    y: 20
                };

                let ptr: *Point = &p;

                printf("%d", (*ptr).x);
                return 0;
            }
        "#
            ),
            "10"
        );
    }

    #[test]
    fn integer_casts() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let a: i64 = 123;
                let b: i32 = a as i32;
                let c: i8 = b as i8;

                printf("%d %d", b, c);
                return 0;
            }
        "#
            ),
            "123 123"
        );
    }

    #[test]
    fn integer_to_float_cast() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let a: i32 = 42;
                let b: f64 = a as f64;

                printf("%.1f", b);
                return 0;
            }
        "#
            ),
            "42.0"
        );
    }

    #[test]
    fn float_to_integer_cast() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let a: f64 = 42.8;
                let b: i32 = a as i32;

                printf("%d", b);
                return 0;
            }
        "#
            ),
            "42"
        );
    }

    #[test]
    fn floating_point_operations() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let a: f64 = 10.0;
                let b: f64 = 2.5;

                printf("%.1f %.1f %.1f %.1f",
                    a + b,
                    a - b,
                    a * b,
                    a / b
                );

                return 0;
            }
        "#
            ),
            "12.5 7.5 25.0 4.0"
        );
    }

    #[test]
    fn float_comparisons() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let a: f64 = 1.5;
                let b: f64 = 2.5;

                printf("%d %d %d",
                    a < b,
                    a == b,
                    a != b
                );

                return 0;
            }
        "#
            ),
            "1 0 1"
        );
    }

    #[test]
    fn string_literal() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                printf("Hello world");
                return 0;
            }
        "#
            ),
            "Hello world"
        );
    }

    #[test]
    fn pointer_indexing() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let arr: [i32; 3] = [10, 20, 30];
                let ptr: *i32 = &arr[0];

                printf("%d %d %d",
                    ptr[0],
                    ptr[1],
                    ptr[2]
                );

                return 0;
            }
        "#
            ),
            "10 20 30"
        );
    }

    #[test]
    fn pointer_index_assignment() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            fn main() -> i32 {
                let arr: [i32; 3] = [10, 20, 30];
                let ptr: *i32 = &arr[0];

                ptr[1] = 42;

                printf("%d", arr[1]);
                return 0;
            }
        "#
            ),
            "42"
        );
    }

    #[test]
    fn mutually_recursive_structs_through_pointers() {
        assert_eq!(
            run_program(
                r#"
            fn printf(format: *char, ...) -> i32;

            struct A {
                b: *B
            }

            struct B {
                a: *A
            }

            fn main() -> i32 {
                let a: A;
                let b: B;

                printf("OK");
                return 0;
            }
        "#
            ),
            "OK"
        );
    }

    // Tests for errors, also by an LLM
    pub fn assert_compile_fails(
        object_file: &str,
        source: &str,
        opt: u8,
        emit_llvm: bool,
    ) -> Result<(), Vec<Diagnostic>> {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join(object_file);

        compile(output.to_str().unwrap(), source, 0, false)
    }

    #[test]
    fn invalid_missing_semicolon() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    let a: i32 = 10
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_missing_closing_brace() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    return 0;
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_missing_closing_parenthesis() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    let a: i32 = (10 + 20;
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_missing_function_parameter_type() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn foo(a:) -> i32 {
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_missing_function_return_type() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn foo() -> {
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_missing_expression() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    let a: i32 = ;
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_missing_binary_operand() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    let a: i32 = 10 + ;
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_malformed_struct_field() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                struct Point {
                    x i32
                }

                fn main() -> i32 {
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_missing_array_length() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    let a: [i32; ] ;
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_undefined_variable() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    return x;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_undefined_function() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    unknown();
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_unknown_type() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    let x: Unknown;
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_duplicate_function() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn foo() -> i32 {
                    return 1;
                }

                fn foo() -> i32 {
                    return 2;
                }

                fn main() -> i32 {
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_duplicate_struct_field() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                struct Point {
                    x: i32,
                    x: i64
                }

                fn main() -> i32 {
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_unknown_struct_field() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                struct Point {
                    x: i32,
                    y: i32
                }

                fn main() -> i32 {
                    let p: Point = Point { x: 1, y: 2 };
                    return p.z;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_unknown_type_in_pointer() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    let p: ***Unknown;
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_assignment_type() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    let x: i32 = 10;
                    x = true;
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_initialization_type() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    let x: i32 = true;
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_binary_operand_types() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    let x: i32 = 10 + true;
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_logical_operand_types() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    let x: bool = 10 && 20;
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_function_argument_count() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn add(a: i32, b: i32) -> i32 {
                    return a + b;
                }

                fn main() -> i32 {
                    return add(1);
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_function_argument_type() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn foo(a: i32) -> i32 {
                    return a;
                }

                fn main() -> i32 {
                    return foo(true);
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_return_type() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn foo() -> i32 {
                    return true;
                }

                fn main() -> i32 {
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_void_return_value() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn foo() {
                    return 10;
                }

                fn main() -> i32 {
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_struct_initializer_field() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                struct Point {
                    x: i32,
                    y: i32
                }

                fn main() -> i32 {
                    let p: Point = Point {
                        x: 1,
                        z: 2
                    };

                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_array_index_type() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    let a: [i32; 3] = [1, 2, 3];
                    return a[true];
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_dereference_non_pointer() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    let x: i32 = 10;
                    return *x;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_address_of_rvalue() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    let p: *i32 = &(10 + 20);
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_field_access_non_struct() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    let x: i32 = 10;
                    return x.field;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_index_non_array() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    let x: i32 = 10;
                    return x[0];
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_break_outside_loop() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    break;
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_continue_outside_loop() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    continue;
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_break_inside_function_called_from_loop() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn foo() {
                    break;
                }

                fn main() -> i32 {
                    while true {
                        foo();
                        break;
                    }

                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_struct_initializer_missing_field() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                struct Point {
                    x: i32,
                    y: i32
                }

                fn main() -> i32 {
                    let p: Point = Point { x: 10 };
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_struct_initializer_wrong_field_type() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                struct Point {
                    x: i32,
                    y: i32
                }

                fn main() -> i32 {
                    let p: Point = Point {
                        x: true,
                        y: 10
                    };

                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_union_initializer_unknown_field() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                union Number {
                    integer: i32,
                    floating: f32
                }

                fn main() -> i32 {
                    let n: Number = Number { unknown: 10 };
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn invalid_array_initializer_element_type() {
        assert!(
            assert_compile_fails(
                "invalid.o",
                r#"
                fn main() -> i32 {
                    let a: [i32; 3] = [1, true, 3];
                    return 0;
                }
            "#,
                0,
                false
            )
            .is_err()
        );
    }
    #[test]
    fn invalid_mutually_recursive_structs() {
        assert_compile_fails(
            "invalid.o",
            r#"
        struct A {
            b: B
        }

        struct B {
            a: A
        }

        fn main() -> i32 {
            return 0;
        }
    "#,
            0,
            false,
        )
        .is_err();
    }

    // TODO maybe generate some ABI tests with C linking
}
