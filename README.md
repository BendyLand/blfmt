# blfmt

A minimally customizable C, C++, and plain-text formatter written in Rust!

### About

`blfmt` stands for *Bland Formatter*. While you could see this as a way to describe its lack of fancy features, it is mainly just named after my game studio: Bland Logic LLC.

It is a text file formatter which accepts a file path (or `stdin`) and some optional flags as arguments, then outputs the formatted result—or writes it back in place if you pass `-w` / `--write`. Nice and simple, at least in theory. 

The idea for this project originated from the desire to have a gofmt style text formatter that worked with C and C++, as well as plain text files. 

However, unlike gofmt, I would like `blfmt` to be very slightly customizable in specific places. I understand that the strictness was an intentional design choice of gofmt, but I personally wanted to allow small changes to be made to the configuration for each file type, such as brace style, the amount of characters in a column, or how many empty lines you want between blocks or paragraphs.

## Usage

Start by building the project via cargo:
```bash
cargo build -r
```
If you would like to use the tool from anywhere in the terminal, move the binary to your local binary directory, or add the directory to your system's PATH:
```bash
# For Unix-like systems
sudo mv target/release/blfmt /usr/local/bin
# OR 
echo 'export PATH="$PATH:$(pwd)/target/release"' >> ~/.bashrc
source ~/.bashrc # apply changes immediately
```

### General Flags

Flags and positional arguments can be placed in any order:
```bash
blfmt [flags + opts] <file-path>
```
 - `-h`, `--help`: Print the help menu and list of supported file extensions (`.cpp`, `.cc`, `.C`, `.c`, `.hpp`, `.hh`, `.H`, `.h`, `.txt`).
 - `-w`, `--write`: Write the formatted output directly back to the target file. Without this flag, `blfmt` prints to `stdout` so you can preview the result safely first.
 - `-`, `--stdin <ext>` (or `--stdin=<ext>`): Read input from `stdin` using the given extension (e.g. `cat main.cpp | blfmt - cpp`, `blfmt --stdin=.c < main.c`, or `blfmt --stdin=txt < notes.txt`), and print the formatted output to `stdout` (`-w` is ignored when reading from `stdin`).

#### Txt Files:
```bash
blfmt path/to/file.txt -o 80 1 -t "Any" "Optional" "Titles"
```
 - `-o` is short for `--opts` / `--options` (meaning "options", and also supports inline `-o=80,1` / `--opts=80,1` / `--options=80:1`).
 - The arguments for the options are the column width and empty-line spacing between paragraphs. 
 - If no options are given, the defaults are used (`-o 80 1`, just like above).
 - Pass `-w` / `--write` if you want to overwrite the `.txt` file in place instead of printing to `stdout`, or pipe text in with `- txt` / `--stdin=txt`.
 - If no titles (`-t` / `--titles`) are given, the program will attempt to infer the location of 
    paragraph breaks based on the existing structure of the text.
    - While this means that the formatter *does* support basic "paragraph inference" 
        to a degree, its behavior is not very consistent. 
 - The most reliable method for formatting text files will always be by manually 
    providing the locations where you want the text to be split, in the form of 
    titles (seen above).

If you have a text file with *extremely* clearly defined paragraphs, 
or if you're just doing a very simple reformat, then you may be lucky enough 
to witness the glory of:
```bash
blfmt path/to/file.txt
```
 - In the cases where this works as intended, it basically feels like magic. 
    - However, these cases are exceptionally rare.
 - Most text files will require a list of titles to be provided in order for them
    to be *accurately* formatted. 
    - Believe it or not, this still tends to be less work than formatting the file manually,
        even if it is a bit tedious in its own way.

 > As cool as it would be, this program does *not* utilize actual magic to function.

#### C/C++ Files:

Supported extensions: `.c`, `.cpp`, `.cc`, `.C`, `.h`, `.hpp`, `.hh`, `.H` (`.h` files are parsed with the C++ grammar so C and C++ headers both work out of the box; use `--stdin=.c` if you specifically want pure C grammar parsing on piped header code).

**Note:** *A wide range of C and modern C++ (through C++20/C++23) constructs—along with common preprocessor/macro patterns—are supported, though unusual macro-heavy code can still trip up parsing in rare spots. Previewing on `stdout` before passing `-w` (or keeping a backup) is always a good idea.*

```bash
blfmt path/to/file.cpp        # preview on stdout
blfmt -w path/to/file.c       # format in place
```
 - C/C++ files will be formatted using my personal favorite style (basically the Stroustrup variant of K&R). 
 - Beyond brace placement, a few opinionated rules are applied automatically:
   - Indentation uses tabs, and lines wrap around column 100 by default (configurable via `-m` / `--max-width`, aligning trailing `&&` / `||` operators in wrapped boolean conditions).
   - Pointer stars (`int* p`) and C++ references (`int& r`, `T&& v`) bind to the type on the left.
   - Multiple declarations on one line (`int *a, *b;`) are split onto their own lines (except inside loop headers like `for`).
   - Functions, structs, classes, unions, multiline enums, `namespace`, and `extern "C"` blocks place `{` on a new line (`namespace` and `extern "C" { ... }` linkage blocks do not indent top-level declarations inside them).
   - Short single-line conditionals/loops can stay on one line without braces (`if (!ok) return -1;`), while multiline or nested control-flow bodies always get `{}`; `do { ... } while (...);` keeps its trailing `while` on the closing-brace line; and `case` / `default` labels sit flush with `switch`.
   - `#include` blocks are sorted within their groups (`<...>` before `"..."`), multiline `#define` backslashes are aligned, preprocessor directives (`#ifdef`, `#line`, etc.) inside `{ ... }` initializer lists are preserved, and visual banner comments are preserved.
 - It is easier to show you than to try to explain all of it:
```c
// Example C/C++ file format

void example(int* count)
{
	if (*count > 0) {
		printf("Condition!\n");
		// do some things here
	}
	else {
		printf("No condition :(\n");
		// do some things here instead
	}
}

int main(void)
{
	int count = 1;
	if (!count) return 0;
	example(&count);
	return 0;
}
```
Make sense? Good!
Don't like it? That's actually pretty reasonable; it's not for everyone. 
But you're in luck! There is support for specifying other styles!

Currently, the formats supported are Allman, K&R, and Stroustrup (case-insensitive; `k&r` is also accepted):
```bash
blfmt path/to/file.c -s knr
blfmt path/to/file.c --style stroustrup
blfmt path/to/file.c --style=allman -w
```
(Note: top level statements will still get newline braces in K&R style. E.g. function and struct definitions)
Stroustrup will be used by default.

You can also customize the maximum column width for long-line wrapping (and multiline `#define` backslash alignment) with `-m` / `--max-width` (or `--width`; default is `100`):
```bash
blfmt path/to/file.c -m 80
blfmt path/to/file.cpp --max-width 120
blfmt path/to/file.cpp --max-width=90 -s allman -w
```

**Known limitations:**
 - Mid-expression preprocessor directives inside function call arguments:

```c
// source: https://github.com/torvalds/linux/blob/master/certs/blacklist.c (line: 335)
        blacklist_keyring =                                                                               
                keyring_alloc(".blacklist",                                                               
                              GLOBAL_ROOT_UID, GLOBAL_ROOT_GID, current_cred(),                           
                              KEY_POS_VIEW | KEY_POS_READ | KEY_POS_SEARCH |                              
                              KEY_POS_WRITE |                                                             
                              KEY_USR_VIEW | KEY_USR_READ | KEY_USR_SEARCH                                
#ifdef CONFIG_SYSTEM_BLACKLIST_AUTH_UPDATE                                                                
                              | KEY_USR_WRITE                                                             
#endif                                                                                                    
                              , KEY_ALLOC_NOT_IN_QUOTA |                                                  
                              KEY_ALLOC_SET_KEEP,                                                         
                              restriction, NULL); 
```
   - Preprocessor directives inside `{ ... }` initializer lists are supported, and `ERROR` nodes are no longer stripped out. However, when `#ifdef` / `#endif` appears mid-expression inside a call argument list like above, tree-sitter cannot parse the split expression cleanly and may collapse the directive onto the surrounding argument line, breaking compilation for that block.

