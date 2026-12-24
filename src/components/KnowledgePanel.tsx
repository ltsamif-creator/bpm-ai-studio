import { useState } from 'react';

interface KnowledgeArticle {
  id: string;
  title: string;
  tags: string[];
  audience: string[];
  excerpt: string;
  score: number;
  file_path: string;
}

interface KnowledgeSearchResult {
  results: KnowledgeArticle[];
  query: string;
  count: number;
}

export default function KnowledgePanel() {
  const [query, setQuery] = useState('');
  const [results, setResults] = useState<KnowledgeArticle[]>([]);
  const [loading, setLoading] = useState(false);
  const [selectedArticle, setSelectedArticle] = useState<KnowledgeArticle | null>(null);
  const [error, setError] = useState<string | null>(null);

  const searchKnowledge = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!query.trim()) return;
    setLoading(true);
    setError(null);
    try {
      const response = await fetch('http://127.0.0.1:3100/mcp', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          jsonrpc: '2.0',
          id: Date.now(),
          method: 'tools/call',
          params: {
            name: 'knowledge_base.search',
            arguments: { query, limit: 10 }
          }
        })
      });
      const data = await response.json();
      const result: KnowledgeSearchResult = data.result;
      if (result) {
        setResults(result.results);
      } else {
        setError(data.error?.message || 'Unknown error');
      }
    } catch (err: any) {
      setError(err.message);
    } finally {
      setLoading(false);
    }
  };

  const selectArticle = (article: KnowledgeArticle) => {
    setSelectedArticle(article);
  };

  return (
    <div className="knowledge-panel">
      <h2>База знаний BPM CBOK</h2>
      <p className="panel-description">
        Статьи по методологии BPM CBOK — контекст для агентов и подсказки для аналитика.
      </p>

      <form onSubmit={searchKnowledge} className="knowledge-search">
        <input
          type="text"
          placeholder="Поиск по статьям (например: узкое место, анализ, шлюз, метрики)..."
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          className="search-input"
        />
        <button type="submit" className="btn btn-primary" disabled={loading}>
          {loading ? 'Поиск...' : 'Искать'}
        </button>
      </form>

      {error && <div className="error-message">{error}</div>}

      {loading && <div className="loading">Загрузка статей...</div>}

      {!loading && results.length > 0 && (
        <div className="results-header">
          Найдено статей: <strong>{results.length}</strong> по запросу «{query}»
        </div>
      )}

      {!loading && results.length === 0 && query && (
        <div className="empty-state">
          Статьи не найдены. Попробуйте другой запрос.
        </div>
      )}

      <div className="articles-list">
        {results.map((article) => (
          <div
            key={article.id}
            className={`article-card ${selectedArticle?.id === article.id ? 'selected' : ''}`}
            onClick={() => selectArticle(article)}
          >
            <div className="article-header">
              <h3>{article.title}</h3>
              <span className="score">Релевантность: {(article.score * 100).toFixed(0)}%</span>
            </div>
            <div className="article-meta">
              {article.tags.map((tag) => (
                <span key={tag} className="tag">#{tag}</span>
              ))}
              {article.audience.length > 0 && (
                <span className="audience">
                  Для: {article.audience.join(', ')}
                </span>
              )}
            </div>
            <div className="article-excerpt">
              {article.excerpt}
            </div>
            <div className="article-file">
              <small>Файл: {article.file_path.split('/').pop()}</small>
            </div>
          </div>
        ))}
      </div>

      {selectedArticle && (
        <div className="article-detail">
          <button
            className="btn btn-secondary"
            onClick={() => setSelectedArticle(null)}
            style={{ marginBottom: '1rem', alignSelf: 'flex-start' }}
          >
            ← Назад к списку
          </button>
          <h2>{selectedArticle.title}</h2>
          <div className="article-meta">
            <span className="tag">ID: {selectedArticle.id}</span>
            {selectedArticle.tags.map((tag) => (
              <span key={tag} className="tag">#{tag}</span>
            ))}
            {selectedArticle.audience.length > 0 && (
              <span className="audience">
                Для: {selectedArticle.audience.join(', ')}
              </span>
            )}
          </div>
          <div className="article-content">
            {selectedArticle.excerpt}
            <br /><br />
            <em>Полный текст статьи доступен в файле: {selectedArticle.file_path}</em>
          </div>
        </div>
      )}

      {!results.length && !query && !loading && (
        <div className="empty-state">
          Введите поисковый запрос, чтобы найти статьи из базы знаний BPM CBOK.
        </div>
      )}
    </div>
  );
}
