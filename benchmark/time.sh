#!/bin/sh
echo -------- O0 --------
echo Speed of 100 compilations:
time bash -c '
for i in {1..100}; do
    ../target/release/compiler -i ../examples/raylib_mouse.tc -o out.o -O0
done
'

echo Clang comparison:
time bash -c '
for i in {1..100}; do
    clang raylib_mouse.c -c -O0
done
'

echo Clang, no headers comparison:
time bash -c '
for i in {1..100}; do
    clang raylib_mouse_no_headers.c -c -O0
done
'

echo -------- O1 --------
echo Speed of 100 compilations:
time bash -c '
for i in {1..100}; do
    ../target/release/compiler -i ../examples/raylib_mouse.tc -o out.o -O1
done
'

echo Clang comparison:
time bash -c '
for i in {1..100}; do
    clang raylib_mouse.c -c -O1
done
'

echo Clang, no headers comparison:
time bash -c '
for i in {1..100}; do
    clang raylib_mouse_no_headers.c -c -O1
done
'

echo -------- O2 --------
echo Speed of 100 compilations:
time bash -c '
for i in {1..100}; do
    ../target/release/compiler -i ../examples/raylib_mouse.tc -o out.o -O2
done
'

echo Clang comparison:
time bash -c '
for i in {1..100}; do
    clang raylib_mouse.c -c -O2
done
'

echo Clang, no headers comparison:
time bash -c '
for i in {1..100}; do
    clang raylib_mouse_no_headers.c -c -O2
done
'

echo -------- O3 --------
echo Speed of 100 compilations:
time bash -c '
for i in {1..100}; do
    ../target/release/compiler -i ../examples/raylib_mouse.tc -o out.o -O3
done
'

echo Clang comparison:
time bash -c '
for i in {1..100}; do
    clang raylib_mouse.c -c -O3
done
'

echo Clang, no headers comparison:
time bash -c '
for i in {1..100}; do
    clang raylib_mouse_no_headers.c -c -O3
done
'
