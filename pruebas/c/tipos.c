#include <stdio.h>
#include <limits.h>
#include <stdint.h>
#include <stdbool.h>

typedef unsigned int uint;
enum Color { ROJO, VERDE = 5, AZUL };

int main(void) {
    int a = INT_MAX;
    unsigned int u = 0;
    u--;
    long long g = 1LL << 40;
    short s = (short)70000;
    unsigned char c = 300;
    signed char sc = 200;
    char letra = 'A' + 2;
    printf("%d %u %lld %d %d %d %c %d\n", a, u, g, s, c, sc, letra, letra);
    printf("%d %d %d\n", ROJO, VERDE, AZUL);
    printf("%lu %lu %lu %lu %lu\n", sizeof(int), sizeof(char), sizeof(double), sizeof(long), sizeof(int *));
    printf("%d %d %d %d\n", 7 / 2, -7 / 2, 7 % 3, -7 % 3);
    printf("%d %d %d %d %d\n", 6 & 3, 6 | 3, 6 ^ 3, ~6, 1 << 5);
    printf("%d %u\n", -16 >> 2, 0xF0000000u >> 28);
    printf("%d %d\n", -1 < 1u, (int)3.99);
    double d = 7 / 2, e = 7 / 2.0;
    printf("%.2f %.2f %f %e %g %g %g\n", d, e, 1.0 / 3, 12345.678, 0.0001, 1e10, 100000.0);
    float f = 0.1f;
    printf("%.10f %.10f %d\n", f, 0.1, f == 0.1);
    bool b = 42;
    printf("%d %d %d\n", b, !b, !!7);
    int x = 5;
    int y = x++;
    y += ++x;
    printf("%d %d\n", x, y);
    x = 10; x += 5; x -= 3; x *= 2; x /= 5; x %= 3; x <<= 4; x |= 3; x ^= 1; x &= 0xFE;
    printf("%d\n", x);
    uint32_t h = 2166136261u;
    for (const char *p = "hola"; *p; p++) { h ^= (unsigned char)*p; h *= 16777619u; }
    printf("%u %x %X %o %#x\n", h, h, h, 8, 255);
    uint64_t big = UINT64_MAX;
    printf("%lu %ld %d\n", big, (long)big, big > 5);
    printf("[%5d] [%-5d] [%05d] [%+d] [% d] [%.3d]\n", 42, 42, 42, 42, 42, 7);
    printf("[%8.3f] [%-8.2f] [%08.2f] [%s] [%10s] [%-10s] [%.2s]\n", 3.14159, 2.5, -2.5, "ab", "ab", "ab", "abcdef");
    printf("[%*d] [%-*d] [%.*f] %%\n", 6, 42, 6, 42, 2, 3.14159);
    printf("%d %d\n", INT_MIN, (int)(char)200);
    int t = 3 > 2 ? 10 : 20, z = (1, 2, 3);
    printf("%d %d %c%c\n", t, z, "xyz"[1], *("xyz" + 2));
    printf("%g %g %g %.0f %.0f\n", 1e-5, 123456789.0, 0.5, 2.5, 3.5);
    return 0;
}
