# VS Code's YAML grammars

The six `*.tmLanguage.json` files here are `extensions/yaml/syntaxes/` of
[microsoft/vscode](https://github.com/microsoft/vscode) at commit
`a247f16f7b7f6e4d56ecf883b442763e19eec096`, unchanged. Each one's `version`
names the commit of
[RedCMD/YAML-Syntax-Highlighter](https://github.com/RedCMD/YAML-Syntax-Highlighter)
that VS Code took it from.

`../grammar.js` tokenizes every YAML file of the repository with them, with and
without Forge's formula injection. They used to be downloaded from
raw.githubusercontent.com on each run, which answered 429 to CI's runners.
To move to a newer VS Code, copy that commit's files over these and change the
commit above.

They are VS Code's, under its MIT licence:

> Copyright (c) 2015 - present Microsoft Corporation
>
> Permission is hereby granted, free of charge, to any person obtaining a copy
> of this software and associated documentation files (the "Software"), to deal
> in the Software without restriction, including without limitation the rights
> to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
> copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all
> copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
> IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
> FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
> AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
> LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
> OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
> SOFTWARE.
