#include <stdio.h>
#include <string.h>
#include <ctype.h>
#include <stdlib.h>

int palindromo(char s[]) {
    int i = 0, j = strlen(s) - 1;
    while (i < j) if (s[i++] != s[j--]) return 0;
    return 1;
}
void invertir(char *s) {
    char *f = s + strlen(s) - 1;
    while (s < f) { char t = *s; *s++ = *f; *f-- = t; }
}
int main() {
    char s[50] = "hola";
    strcat(s, " mundo");
    printf("%s %lu %d\n", s, strlen(s), (int)sizeof(s));
    for (int i = 0; s[i] != '\0'; i++) s[i] = toupper(s[i]);
    puts(s);
    invertir(s);
    puts(s);
    printf("%d %d\n", palindromo("reconocer"), palindromo("casa"));
    printf("%d %d %d\n", strcmp("a", "b") < 0, strcmp("b", "a") > 0, strcmp("a", "a"));
    char *p = strchr("archivo.txt", '.');
    printf("%s %s\n", p, strstr("algoritmo", "rit"));
    char linea[] = "uno,dos;tres";
    for (char *t = strtok(linea, ",;"); t; t = strtok(NULL, ",;")) printf("[%s]", t);
    printf("\n");
    int cuenta[26] = {0};
    for (const char *q = "programacion"; *q; ++q) cuenta[*q - 'a']++;
    for (int i = 0; i < 26; i++) if (cuenta[i]) printf("%c%d ", 'a' + i, cuenta[i]);
    printf("\n");
    char buf[40];
    int n = sprintf(buf, "%03d-%s-%.1f", 7, "x", 2.25);
    printf("%s %d %d %.2f\n", buf, n, atoi("  -42abc"), atof("3.75xyz"));
    char *dias[] = {"lun", "mar", "mie"};
    for (int i = 0; i < 3; i++) printf("%s%c", dias[i], i == 2 ? '\n' : ' ');
    char m[3][4] = {"abc", "de", "f"};
    printf("%c%c%s %lu\n", m[0][2], m[1][0], m[2], sizeof m);
    int a, b; char op;
    printf("%d ", sscanf("12 + 30", "%d %c %d", &a, &op, &b));
    printf("%d%c%d\n", a, op, b);
    char *c = strdup("copia"); c[0] = 'C'; puts(c); free(c);
    memset(buf, '*', 5); buf[5] = 0; puts(buf);
    printf("%d %d %c\n", isdigit('5') != 0, isalpha('5') != 0, tolower('Q'));
    printf("tab\tfin\\ \"comillas\" \x41 \101 ñandú\n");
    return 0;
}
