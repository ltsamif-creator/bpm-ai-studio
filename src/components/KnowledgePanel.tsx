import { useMemo, useState } from 'react';
import MarkdownView from './Markdown';
import { BookIcon, SearchIcon, SparklesIcon, XIcon } from './icons';

interface Article {
  id: string;
  slug: string;
  title: string;
  tags: string[];
  audience: string[];
  related: string[];
  updated: string;
  body: string;
}

const RAW_ARTICLES = import.meta.glob('../../knowledge/*.md', {
  query: '?raw',
  import: 'default',
  eager: true,
}) as Record<string, string>;

function parseList(value: string | undefined): string[] {
  if (!value) return [];
  const trimmed = value.trim();
  if (trimmed.startsWith('[') && trimmed.endsWith(']')) {
    return trimmed
      .slice(1, -1)
      .split(',')
      .map((item) => item.trim().replace(/^["']|["']$/g, ''))
      .filter(Boolean);
  }
  return trimmed
    .split(',')
    .map((item) => item.trim())
    .filter(Boolean);
}

function parseArticle(path: string, raw: string): Article {
  const slug = path.split('/').pop()?.replace(/\.md$/, '') || path;
  let body = raw.replace(/\r\n/g, '\n');
  const meta: Record<string, string> = {};

  if (body.startsWith('---\n')) {
    const end = body.indexOf('\n---', 4);
    if (end !== -1) {
      const frontmatter = body.slice(4, end);
      for (const line of frontmatter.split('\n')) {
        const colon = line.indexOf(':');
        if (colon > 0) {
          meta[line.slice(0, colon).trim()] = line.slice(colon + 1).trim();
        }
      }
      body = body.slice(end + 4).replace(/^\n+/, '');
    }
  }

  const firstHeading = body.match(/^#\s+(.+)$/m);
  const title = (meta.title || firstHeading?.[1] || slug).trim();

  return {
    id: meta.id || slug,
    slug,
    title,
    tags: parseList(meta.tags),
    audience: parseList(meta.audience),
    related: parseList(meta.related),
    updated: meta.updated || '',
    body,
  };
}

const ARTICLES: Article[] = Object.entries(RAW_ARTICLES)
  .map(([path, raw]) => parseArticle(path, raw))
  .sort((a, b) => a.slug.localeCompare(b.slug));

const ARTICLE_BY_ID = new Map(ARTICLES.map((article) => [article.id, article]));
const ARTICLE_BY_SLUG = new Map(ARTICLES.map((article) => [article.slug, article]));

function plainText(markdown: string): string {
  return markdown
    .replace(/```[\s\S]*?```/g, ' ')
    .replace(/^\|.*\|$/gm, ' ')
    .replace(/[#>*`_~[\]()|-]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

function makeSnippet(body: string, terms: string[]): string {
  const flat = plainText(body);
  const lower = flat.toLowerCase();
  let pos = -1;
  for (const term of terms) {
    const found = lower.indexOf(term);
    if (found !== -1 && (pos === -1 || found < pos)) pos = found;
  }
  if (pos === -1) {
    return flat.length > 170 ? `${flat.slice(0, 170).trim()}…` : flat;
  }
  const start = Math.max(0, pos - 70);
  const end = Math.min(flat.length, pos + 150);
  const prefix = start > 0 ? '…' : '';
  const suffix = end < flat.length ? '…' : '';
  return `${prefix}${flat.slice(start, end).trim()}${suffix}`;
}

interface ArticleMatch {
  article: Article;
  snippet: string;
  score: number;
}

function searchArticles(query: string): ArticleMatch[] {
  const terms = query
    .toLowerCase()
    .split(/\s+/)
    .map((term) => term.trim())
    .filter(Boolean);

  if (terms.length === 0) {
    return ARTICLES.map((article) => ({
      article,
      snippet: makeSnippet(article.body, []),
      score: 0,
    }));
  }

  const phrase = terms.join(' ');
  const matches: ArticleMatch[] = [];
  for (const article of ARTICLES) {
    const title = article.title.toLowerCase();
    const tags = article.tags.join(' ').toLowerCase();
    const body = article.body.toLowerCase();
    let score = 0;
    if (title.includes(phrase)) score += 10;
    if (tags.includes(phrase)) score += 5;
    for (const term of terms) {
      if (title.includes(term)) score += 3;
      if (tags.includes(term)) score += 2;
      if (body.includes(term)) score += 1;
    }
    if (score > 0) {
      matches.push({
        article,
        snippet: makeSnippet(article.body, terms),
        score,
      });
    }
  }
  matches.sort((a, b) => b.score - a.score || a.article.slug.localeCompare(b.article.slug));
  return matches;
}

const ALL_TAGS: string[] = (() => {
  const counts = new Map<string, number>();
  for (const article of ARTICLES) {
    for (const tag of article.tags) {
      counts.set(tag, (counts.get(tag) || 0) + 1);
    }
  }
  return Array.from(counts.entries())
    .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
    .slice(0, 12)
    .map(([tag]) => tag);
})();

export default function KnowledgePanel() {
  const [query, setQuery] = useState('');
  const [selectedId, setSelectedId] = useState<string | null>(ARTICLES[0]?.id ?? null);

  const matches = useMemo(() => searchArticles(query), [query]);
  const activeArticle = useMemo(() => {
    if (matches.length === 0) return null;
    const selected = ARTICLES.find((article) => article.id === selectedId) || null;
    if (selected && matches.some((match) => match.article.id === selected.id)) return selected;
    return matches[0].article;
  }, [matches, selectedId]);

  const activeTags = query
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean);

  const openArticle = (articleId: string) => {
    setSelectedId(articleId);
  };

  const openRelated = (refId: string) => {
    const target = ARTICLE_BY_ID.get(refId) || ARTICLE_BY_SLUG.get(refId);
    if (!target) return;
    setQuery('');
    setSelectedId(target.id);
  };

  const toggleTag = (tag: string) => {
    setQuery((current) => (current.trim().toLowerCase() === tag.toLowerCase() ? '' : tag));
  };

  return (
    <div className="kb-layout">
      <aside className="kb-sidebar">
        <div className="kb-sidebar-head">
          <div className="kb-title-row">
            <span className="kb-icon">
              <BookIcon size={18} />
            </span>
            <div>
              <h1 className="kb-title">База знаний BPM CBOK</h1>
              <p className="kb-subtitle">
                Методология, принципы и правила моделирования — для аналитика и ИИ-агента
              </p>
            </div>
          </div>

          <div className="kb-search">
            <SearchIcon size={16} className="kb-search-icon" />
            <input
              type="text"
              className="kb-search-input"
              placeholder="Поиск по статьям: узкое место, шлюз, KPI…"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              aria-label="Поиск по базе знаний"
            />
            {query && (
              <button
                type="button"
                className="kb-search-clear"
                onClick={() => setQuery('')}
                title="Очистить поиск"
              >
                <XIcon size={14} />
              </button>
            )}
          </div>

          <div className="kb-tags" aria-label="Популярные темы">
            {ALL_TAGS.map((tag) => {
              const active = query.trim().toLowerCase() === tag.toLowerCase();
              return (
                <button
                  key={tag}
                  type="button"
                  className={`kb-tag ${active ? 'is-active' : ''}`}
                  onClick={() => toggleTag(tag)}
                >
                  #{tag}
                </button>
              );
            })}
          </div>

          <div className="kb-count">
            {query ? (
              <>
                Найдено статей: <strong>{matches.length}</strong> из {ARTICLES.length}
              </>
            ) : (
              <>
                Статей в базе: <strong>{ARTICLES.length}</strong>
              </>
            )}
          </div>
        </div>

        <div className="kb-list">
          {matches.length === 0 && (
            <div className="kb-empty">
              <p>По запросу «{query}» ничего не найдено.</p>
              <button type="button" className="btn btn-secondary btn-sm" onClick={() => setQuery('')}>
                Сбросить поиск
              </button>
            </div>
          )}

          {matches.map(({ article, snippet }) => {
            const active = activeArticle?.id === article.id;
            return (
              <button
                key={article.id}
                type="button"
                className={`kb-list-item ${active ? 'is-active' : ''}`}
                onClick={() => openArticle(article.id)}
              >
                <span className="kb-list-item-title">{article.title}</span>
                <span className="kb-list-item-excerpt">{snippet}</span>
                <span className="kb-list-item-meta">
                  {article.tags.slice(0, 3).map((tag) => (
                    <span key={tag} className="kb-list-tag">
                      #{tag}
                    </span>
                  ))}
                </span>
              </button>
            );
          })}
        </div>
      </aside>

      <section className="kb-reader">
        {activeArticle ? (
          <article className="kb-article" key={activeArticle.id}>
            <div className="kb-article-header">
              <div className="kb-article-kicker">
                <BookIcon size={14} />
                BPM CBOK · {activeArticle.id}
                {activeArticle.updated && <span> · обновлено {activeArticle.updated}</span>}
              </div>
              <h2 className="kb-article-title">{activeArticle.title}</h2>
              <div className="kb-article-meta">
                {activeArticle.tags.map((tag) => {
                  const highlighted = activeTags.includes(tag.toLowerCase());
                  return (
                    <button
                      key={tag}
                      type="button"
                      className={`kb-article-tag ${highlighted ? 'is-active' : ''}`}
                      onClick={() => toggleTag(tag)}
                    >
                      #{tag}
                    </button>
                  );
                })}
                {activeArticle.audience.length > 0 && (
                  <span className="kb-article-audience">
                    Для: {activeArticle.audience.join(', ')}
                  </span>
                )}
              </div>
            </div>

            <MarkdownView source={activeArticle.body} />

            {activeArticle.related.length > 0 && (
              <div className="kb-related">
                <div className="kb-related-title">Связанные статьи</div>
                <div className="kb-related-list">
                  {activeArticle.related.map((refId) => {
                    const related = ARTICLE_BY_ID.get(refId) || ARTICLE_BY_SLUG.get(refId);
                    if (!related) return null;
                    return (
                      <button
                        key={refId}
                        type="button"
                        className="kb-related-link"
                        onClick={() => openRelated(refId)}
                      >
                        <span className="kb-related-link-title">{related.title}</span>
                        <span className="kb-related-link-meta">#{related.tags.slice(0, 2).join(' #')}</span>
                      </button>
                    );
                  })}
                </div>
              </div>
            )}

            <div className="kb-note">
              <SparklesIcon size={16} />
              <span>
                Эти же статьи доступны ИИ-агенту через MCP-инструмент{' '}
                <code>knowledge_base.search</code>: агент опирается на BPM CBOK при анализе и
                генерации уточняющих вопросов.
              </span>
            </div>
          </article>
        ) : (
          <div className="kb-reader-empty">
            <BookIcon size={30} />
            <p>Выберите статью слева или измените поисковый запрос.</p>
          </div>
        )}
      </section>
    </div>
  );
}
