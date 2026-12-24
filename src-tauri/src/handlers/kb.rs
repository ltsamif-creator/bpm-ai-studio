use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use tracing::{debug, info};

pub struct KnowledgeBase {
    articles: Vec<KnowledgeArticle>,
    articles_dir: String,
}

#[derive(Debug, Clone)]
struct KnowledgeArticle {
    id: String,
    title: String,
    tags: Vec<String>,
    audience: Vec<String>,
    related: Vec<String>,
    updated: String,
    content: String,
    file_path: String,
}

impl KnowledgeBase {
    pub fn new(articles_dir: &str) -> Self {
        let mut articles = Vec::new();
        let dir = Path::new(articles_dir);

        if dir.exists() && dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().map_or(false, |e| e == "md") {
                        if let Some(article) = Self::parse_article(&path) {
                            articles.push(article);
                        }
                    }
                }
            }
        }

        info!("Knowledge base loaded: {} articles from {}", articles.len(), articles_dir);
        Self {
            articles,
            articles_dir: articles_dir.to_string(),
        }
    }

    fn parse_article(path: &Path) -> Option<KnowledgeArticle> {
        let content = std::fs::read_to_string(path).ok()?;
        let file_path = path.to_string_lossy().to_string();

        // Parse YAML frontmatter between --- markers
        let (frontmatter, body) = Self::extract_frontmatter(&content);

        let file_stem = path.file_stem()?.to_string_lossy().to_string();

        let id = frontmatter
            .get("id")
            .cloned()
            .unwrap_or_else(|| file_stem.clone());

        let title = frontmatter
            .get("title")
            .cloned()
            .unwrap_or_else(|| id.clone());

        let tags = Self::parse_csv_list(frontmatter.get("tags"));
        let audience = Self::parse_csv_list(frontmatter.get("audience"));
        let related = Self::parse_csv_list(frontmatter.get("related"));
        let updated = frontmatter.get("updated").cloned().unwrap_or_default();

        Some(KnowledgeArticle {
            id,
            title,
            tags,
            audience,
            related,
            updated,
            content: body.trim().to_string(),
            file_path,
        })
    }

    fn extract_frontmatter(content: &str) -> (HashMap<String, String>, String) {
        let mut map = HashMap::new();
        let mut body = content.to_string();

        if content.starts_with("---\n") {
            if let Some(end_idx) = content[4..].find("\n---") {
                let fm_section = &content[4..4 + end_idx];
                body = content[4 + end_idx + 5..].to_string(); // skip "\n---\n"

                for line in fm_section.lines() {
                    if let Some(colon_idx) = line.find(':') {
                        let key = line[..colon_idx].trim().to_string();
                        let value = line[colon_idx + 1..].trim().trim_matches('"').to_string();
                        map.insert(key, value);
                    }
                }
            }
        }

        (map, body)
    }

    fn parse_csv_list(value: Option<&String>) -> Vec<String> {
        match value {
            Some(v) if v.starts_with('[') && v.ends_with(']') => {
                let inner = &v[1..v.len() - 1];
                inner
                    .split(',')
                    .map(|s| s.trim().trim_matches('"').to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            }
            Some(v) => v
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
            None => Vec::new(),
        }
    }

    /// Поиск статей по запросу. Возвращает отсортированные по релевантности результаты.
    pub fn search(&self, query: &str, limit: Option<usize>) -> Vec<SearchResult> {
        let query_lower = query.to_lowercase();
        let query_terms: Vec<&str> = query_lower
            .split_whitespace()
            .filter(|t| !t.is_empty())
            .collect();

        if query_terms.is_empty() {
            return Vec::new();
        }

        let mut results: Vec<SearchResult> = self
            .articles
            .iter()
            .filter_map(|article| {
                let score = Self::score_article(article, &query_terms, &query_lower);
                if score > 0.0 {
                    Some(SearchResult {
                        id: article.id.clone(),
                        title: article.title.clone(),
                        tags: article.tags.clone(),
                        audience: article.audience.clone(),
                        excerpt: Self::make_excerpt(&article.content, &query_terms),
                        score,
                        file_path: article.file_path.clone(),
                    })
                } else {
                    None
                }
            })
            .collect();

        results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));

        if let Some(limit) = limit {
            results.truncate(limit);
        }

        results
    }

    fn score_article(
        article: &KnowledgeArticle,
        query_terms: &[&str],
        query_lower: &str,
    ) -> f64 {
        let mut score: f64 = 0.0;

        let title_lower = article.title.to_lowercase();
        let content_lower = article.content.to_lowercase();
        let tags_joined = article.tags.join(" ").to_lowercase();

        // Точное совпадение запроса в заголовке — высокий вес
        if title_lower.contains(query_lower) {
            score += 10.0;
        }

        // Точное совпадение запроса в тегах
        if tags_joined.contains(query_lower) {
            score += 5.0;
        }

        // Совпадение отдельных терминов
        for term in query_terms {
            if title_lower.contains(term) {
                score += 3.0;
            }
            if tags_joined.contains(term) {
                score += 2.0;
            }
            if content_lower.contains(term) {
                score += 1.0;
            }
        }

        // Бонус за совпадение audience (полезно для фильтрации, но не для скоринга)
        // Не добавляем очки за audience, так как это фильтр, а не релевантность

        score
    }

    fn make_excerpt(content: &str, query_terms: &[&str]) -> String {
        // Находим первое вхождение любого термина и берем контекст Around него
        let content_lower = content.to_lowercase();
        let mut best_pos: Option<usize> = None;
        let mut best_len = 0;

        for term in query_terms {
            if let Some(pos) = content_lower.find(term) {
                if best_pos.map_or(true, |bp| pos < bp) {
                    best_pos = Some(pos);
                    best_len = term.len();
                }
            }
        }

        match best_pos {
            Some(pos) => {
                let start = pos.saturating_sub(120);
                let end = (pos + best_len + 120).min(content.len());
                let excerpt = &content[start..end];
                if start > 0 {
                    format!("...{}...", excerpt)
                } else if end < content.len() {
                    format!("{}...", excerpt)
                } else {
                    excerpt.to_string()
                }
            }
            None => {
                // Вернем начало статьи
                let end = 200.min(content.len());
                if end < content.len() {
                    format!("{}...", &content[..end])
                } else {
                    content.to_string()
                }
            }
        }
    }

    pub fn get_article_by_id(&self, id: &str) -> Option<&KnowledgeArticle> {
        self.articles.iter().find(|a| a.id == id)
    }

    pub fn all_articles(&self) -> &[KnowledgeArticle] {
        &self.articles
    }
}

#[derive(Debug, Clone, serde::Serialize)]
struct SearchResult {
    id: String,
    title: String,
    tags: Vec<String>,
    audience: Vec<String>,
    excerpt: String,
    score: f64,
    file_path: String,
}

#[derive(Clone)]
pub struct KnowledgeHandlers {
    kb: Arc<KnowledgeBase>,
}

impl KnowledgeHandlers {
    pub fn new(articles_dir: &str) -> Self {
        Self {
            kb: Arc::new(KnowledgeBase::new(articles_dir)),
        }
    }

    pub async fn search(&self, args: Value) -> Result<Value, Value> {
        let query = args.get("query")
            .and_then(|v| v.as_str())
            .ok_or_else(|| json!({ "code": -32602, "message": "Missing 'query'" }))?;

        let limit = args.get("limit")
            .and_then(|v| v.as_u64())
            .map(|v| v as usize);

        let results = self.kb.search(query, limit);

        debug!("knowledge_base.search: query='{}' results={}", query, results.len());

        Ok(json!({
            "results": results,
            "query": query,
            "count": results.len()
        }))
    }
}
