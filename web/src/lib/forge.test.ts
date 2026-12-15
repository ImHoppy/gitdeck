import { describe, expect, test } from 'bun:test'
import { commitUrl, fileUrl, forgeHost, hostedRef, issueUrl, qualify } from './forge'

describe('forge', () => {
  test('urls follow the host', () => {
    expect(forgeHost('a/b')).toBeNull()
    expect(forgeHost('git.example.org/a/b')).toBe('git.example.org')
    expect(commitUrl('a/b', 'abc')).toBe('https://github.com/a/b/commit/abc')
    expect(commitUrl('git.example.org/a/b', 'abc')).toBe('https://git.example.org/a/b/commit/abc')
    expect(issueUrl('git.example.org/a/b', 3)).toBe('https://git.example.org/a/b/issues/3')
    expect(fileUrl('a/b', 'HEAD', 'x.png', true)).toBe('https://github.com/a/b/raw/HEAD/x.png')
    expect(fileUrl('git.example.org/a/b', 'main', 'docs/x.md', false)).toBe('https://git.example.org/a/b/src/main/docs/x.md')
  })

  test('references in a Forgejo text stay on its host', () => {
    expect(qualify('o/r', 'git.example.org/a/b')).toBe('git.example.org/o/r')
    expect(qualify('o/r', 'a/b')).toBe('o/r')
    expect(hostedRef('https://github.com/a/b/pull/12', null)).toEqual({ repo: 'a/b', number: 12 })
    expect(hostedRef('https://git.example.org/a/b/pulls/12#issuecomment-3', 'git.example.org/x/y')).toEqual({ repo: 'git.example.org/a/b', number: 12 })
    expect(hostedRef('https://git.example.org/a/b/pulls/12', 'x/y')).toBeNull()
    expect(hostedRef('https://other.org/a/b/pulls/12', 'git.example.org/x/y')).toBeNull()
  })
})
